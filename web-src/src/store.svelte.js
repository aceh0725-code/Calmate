// App state. It is reactive ($state): screens follow it without being told to redraw.
import { SvelteMap } from 'svelte/reactivity';
import { api } from './api.js';
import * as outbox from './outbox.js';
import { dayOf } from './ui.js';
import { syncPush } from './push.js';

/**
 * @typedef {{ id: number, nickname: string, kcal_goal: number }} Friend
 * @typedef {{ id: number, name: string, nickname: string, kcal_goal: number, code: string,
 *   friends: Friend[], incoming: any[], outgoing: any[], weight_goal: number | null,
 *   fast_start: number | null, fast_hours: number, remind: boolean }} Me
 */

export const S = $state({
  /** @type {Me | null} */
  me: null,
  fid: +localStorage.getItem('fid') || 0, // friend shown on the friend screen
  today: dayOf(),
  day: dayOf(),
  /** queued meals not yet on the server (with object URLs) @type {any[]} */
  local: [],
  ftab: 'meals', // friend screen tab
  route: location.hash,
});

/** `${uid}:${day}` -> /api/days response */
export const days = new SvelteMap();

export const dayData = (uid, day) => days.get(`${uid}:${day}`);

const inflight = new Map();
/** Fetches a person's day (cached until `force`). */
export function loadDay(uid, day, force = false) {
  const k = `${uid}:${day}`;
  if (!force && (days.has(k) || inflight.has(k))) return inflight.get(k);
  const p = api(`/days/${day}?user=${uid}`)
    .then((raw) => {
      const d = $state(raw); // deep, so a screen can change a field in place
      days.set(k, d);
      watchStickers(uid, day, d);
    })
    .catch((e) => console.warn('day load failed', e))
    .finally(() => inflight.delete(k));
  inflight.set(k, p);
  return p;
}

// The NAS cuts stickers out in the background when the phone couldn't:
// poll a fresh meal's day for a little while until its sticker shows up.
const watching = new Set();
function watchStickers(uid, day, d) {
  const k = `${uid}:${day}`;
  const fresh = d.meals.some((m) => !m.sticker && Date.now() / 1000 - m.created_at < 180);
  if (!fresh || watching.has(k)) return;
  watching.add(k);
  setTimeout(() => {
    watching.delete(k);
    loadDay(uid, day, true);
  }, 3000);
}

export function findMeal(id) {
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
  S.local = (await outbox.pending()).map((m) => ({
    ...m,
    photoUrl: URL.createObjectURL(m.photo),
    stickerUrl: m.sticker ? URL.createObjectURL(m.sticker) : null,
  }));
}

/** Sends the outbox and reloads the days it touched. */
export async function sync() {
  const before = S.local.map((m) => `${m.owner || S.me.id}:${m.day}`);
  const n = await outbox.flush();
  if (n) for (const k of new Set(before)) loadDay(+k.split(':')[0], k.split(':')[1], true);
  await refreshLocal();
}

export async function reloadMe() {
  S.me = await api('/me');
}

export const friendOf = (id) => S.me.friends.find((f) => f.id === id);
/** The friend picked on the friend screen (the first one by default). */
export const curFriend = () => friendOf(S.fid) || S.me.friends[0];
export function pickFriend(id) {
  S.fid = id;
  localStorage.setItem('fid', id);
}

export const go = (hash) => { location.hash = hash; };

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
  }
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

const ranges = new SvelteMap(); // `${from}:${to}` -> history rows by day
const fetched = new Map(); // same key -> { at, loading }
/**
 * History rows for a range (null until they arrive), fetched again when older
 * than 20 s since meals may have changed. Safe to call while rendering: the
 * fetch starts after it.
 */
export function rows(from, to) {
  const k = `${from}:${to}`;
  const f = fetched.get(k);
  if (!f || (!f.loading && Date.now() - f.at > 20e3)) {
    fetched.set(k, { at: f?.at || 0, loading: true });
    api(`/history?from=${from}&to=${to}`)
      .then((r) => ranges.set(k, new Map(r.map((x) => [x.day, x]))))
      .catch(() => {})
      .finally(() => fetched.set(k, { at: Date.now(), loading: false }));
  }
  return ranges.get(k) || null;
}
