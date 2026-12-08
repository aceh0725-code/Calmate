// App state. Screens read `S` and call `render()` after changing it.
import { api } from './api.js';
import * as outbox from './outbox.js';
import { dayOf } from './ui.js';

export const S = {
  me: null, // { id, name, nickname, kcal_goal, code, friends: [{id, nickname, kcal_goal}], incoming, outgoing }
  fid: +localStorage.getItem('fid') || 0, // friend shown on the friend screen
  today: dayOf(),
  day: dayOf(),
  days: new Map(), // `${uid}:${day}` -> /api/days response
  local: [], // queued meals not yet on the server (with object URLs)
  ftab: 'meals', // friend screen tab
};

let renderFn = () => {};
export const setRender = (f) => (renderFn = f);
export const render = () => renderFn();

export const dayData = (uid, day) => S.days.get(`${uid}:${day}`);

const inflight = new Map();
/** Fetches a person's day (cached until `force`), then re-renders. */
export function loadDay(uid, day, force = false) {
  const k = `${uid}:${day}`;
  if (!force && (S.days.has(k) || inflight.has(k))) return inflight.get(k);
  const p = api(`/days/${day}?user=${uid}`)
    .then((d) => {
      S.days.set(k, d);
      watchStickers(uid, day, d);
      render();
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
  for (const [k, d] of S.days) {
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
  render();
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
  render();
}
