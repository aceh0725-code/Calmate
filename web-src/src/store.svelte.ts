// App state. It is reactive ($state): screens follow it without being told to redraw.
import { SvelteMap } from 'svelte/reactivity';
import { api } from './api.ts';
import * as outbox from './outbox.ts';
import { dayOf } from './ui.ts';
import { syncPush } from './push.ts';
import type { Day, Friend, HistoryRow, LocalMeal, Me, Queued } from './types.ts';

export const S = $state({
  me: null as Me | null,
  fid: +(localStorage.getItem('fid') ?? 0), // friend shown on the friend screen
  today: dayOf(),
  day: dayOf(),
  /** queued meals not yet on the server (with object URLs) */
  local: [] as LocalMeal[],
  ftab: 'meals', // friend screen tab
  route: location.hash,
});

/** The signed-in user. Screens past the login only render while there is one. */
export const me = (): Me => S.me!;

/** Drops the oldest entries past `max`, except those `keep` wants (what is on screen). */
function trim<K, V>(m: Map<K, V>, max: number, keep: (k: K) => boolean = () => false) {
  for (const k of m.keys()) {
    if (m.size <= max) return;
    if (!keep(k)) m.delete(k);
  }
}

/** `${uid}:${day}` -> /api/days response (the 40 last loaded; older ones load again when needed) */
export const days = new SvelteMap<string, Day>();

export const dayData = (uid: number, day: string) => days.get(`${uid}:${day}`);

const inflight = new Map<string, Promise<void>>();
/** Fetches a person's day (cached until `force`). */
export function loadDay(uid: number, day: string, force = false): Promise<void> | undefined {
  const k = `${uid}:${day}`;
  if (!force && (days.has(k) || inflight.has(k))) return inflight.get(k);
  const p = api<Day>(`/days/${day}?user=${uid}`)
    .then((raw) => {
      const d = $state(raw); // deep, so a screen can change a field in place
      days.delete(k); // re-insert: the map's order is oldest-used first
      days.set(k, d);
      trim(days, 40, (key) => key.endsWith(':' + S.day));
      watchStickers(uid, day, d);
    })
    .catch((e) => console.warn('day load failed', e))
    .finally(() => inflight.delete(k));
  inflight.set(k, p);
  return p;
}

// The NAS cuts stickers out in the background when the phone couldn't:
// poll a fresh meal's day for a little while until its sticker shows up.
const watching = new Set<string>();
function watchStickers(uid: number, day: string, d: Day) {
  const k = `${uid}:${day}`;
  const fresh = d.meals.some((m) => !m.sticker && Date.now() / 1000 - m.created_at < 180);
  if (!fresh || watching.has(k)) return;
  watching.add(k);
  setTimeout(() => {
    watching.delete(k);
    loadDay(uid, day, true);
  }, 3000);
}

export function findMeal(id: number) {
  for (const [k, d] of days) {
    const m = d.meals.find((x) => x.id === id);
    if (m) return { meal: m, uid: +k.split(':')[0], day: d.day };
  }
  return null;
}

export async function refreshLocal() {
  for (const m of S.local) {
    URL.revokeObjectURL(m.photoUrl);
    if (m.stickerUrl) URL.revokeObjectURL(m.stickerUrl);
  }
  S.local = (await outbox.pending()).map((m: Queued) => ({
    ...m,
    photoUrl: URL.createObjectURL(m.photo),
    stickerUrl: m.sticker ? URL.createObjectURL(m.sticker) : null,
  }));
}

/** Sends the outbox and reloads the days it touched. */
export async function sync() {
  const before = S.local.map((m) => `${m.owner || me().id}:${m.day}`);
  const n = await outbox.flush();
  if (n) for (const k of new Set(before)) loadDay(+k.split(':')[0], k.split(':')[1], true);
  await refreshLocal();
}

export async function reloadMe() {
  S.me = await api<Me>('/me');
}

export const friendOf = (id: number): Friend | undefined => me().friends.find((f) => f.id === id);
/** The friend picked on the friend screen (the first one by default). */
export const curFriend = (): Friend | undefined => friendOf(S.fid) || me().friends[0];
export function pickFriend(id: number) {
  S.fid = id;
  localStorage.setItem('fid', String(id));
}

export const go = (hash: string) => { location.hash = hash; };

/** After login (or on launch): who am I, then send what the outbox holds. */
export async function start() {
  try {
    await reloadMe();
  } catch {
    S.me = null;
  }
  if (S.me) {
    await refreshLocal();
    sync();
    syncPush();
    live(true);
  }
}

let events: EventSource | null = null;
/**
 * Live updates (SSE) while the app is in front: the server names whose diary
 * changed (a friend's edit, the AI's answer) and the shown day reloads.
 */
export function live(on: boolean) {
  if (!on || !S.me) {
    events?.close();
    events = null;
    return;
  }
  if (events) return;
  events = new EventSource('/api/events');
  events.onmessage = (e) => {
    if (!S.me) return live(false);
    const uid = +e.data;
    if (!uid) return void refresh(); // the server dropped some: reload everything shown
    if (days.has(`${uid}:${S.day}`)) loadDay(uid, S.day, true);
  };
}

/** Pull what friends may have changed: requests, goals, both diaries. */
export async function refresh() {
  if (!S.me) return;
  S.today = dayOf();
  sync();
  await reloadMe().catch(() => {});
  loadDay(S.me.id, S.day, true);
  const f = curFriend();
  if (f) loadDay(f.id, S.day, true);
}

const ranges = new SvelteMap<string, Map<string, HistoryRow>>(); // `${from}:${to}` -> history rows by day
const fetched = new Map<string, { at: number; loading: boolean }>();
/**
 * History rows for a range (null until they arrive), fetched again when older
 * than 20 s since meals may have changed. Safe to call while rendering: the
 * fetch starts after it.
 */
export function rows(from: string, to: string): Map<string, HistoryRow> | null {
  const k = `${from}:${to}`;
  const f = fetched.get(k);
  if (!f || (!f.loading && Date.now() - f.at > 20e3)) {
    fetched.set(k, { at: f?.at || 0, loading: true });
    api<HistoryRow[]>(`/history?from=${from}&to=${to}`)
      .then((r) => ranges.set(k, new Map(r.map((x) => [x.day, x]))))
      .catch(() => {})
      .finally(() => fetched.set(k, { at: Date.now(), loading: false }));
  }
  return ranges.get(k) || null;
}
