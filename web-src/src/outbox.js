// Offline outbox: meals are saved here first and sent when the server is reachable
// (e.g. the iPhone's Tailscale is off). Photos and stickers stay as Blobs in IndexedDB.
import { api, HttpError } from './api.js';

const DB = 'calmate', STORE = 'outbox';
let dbp;
function db() {
  dbp ||= new Promise((res, rej) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE, { keyPath: 'key', autoIncrement: true });
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
  return dbp;
}
async function tx(mode, fn) {
  const d = await db();
  return new Promise((res, rej) => {
    const t = d.transaction(STORE, mode);
    const out = fn(t.objectStore(STORE));
    t.oncomplete = () => res(out?.result);
    t.onerror = () => rej(t.error);
  });
}

export const pending = () => tx('readonly', (s) => s.getAll());
export const add = (m) => tx('readwrite', (s) => s.add({ ...m, at: Date.now() }));
const drop = (key) => tx('readwrite', (s) => s.delete(key));

let flushing = null;
/** Sends everything queued; returns how many were sent. Safe to call often. */
export function flush() {
  flushing ||= (async () => {
    let sent = 0;
    for (const m of await pending()) {
      try {
        const f = new FormData();
        f.append('day', m.day);
        f.append('meal_type', m.meal_type);
        if (m.owner) f.append('user', m.owner);
        f.append('photo', m.photo, 'photo.jpg');
        if (m.sticker) f.append('sticker', m.sticker, 'sticker');
        const r = await api('/meals', { method: 'POST', body: f });
        if (m.items?.length || m.note) {
          await api(`/meals/${r.id}`, { method: 'PATCH', json: { items: m.items, note: m.note || '', status: m.items?.length ? 'confirmed' : undefined } });
        }
        await drop(m.key);
        sent++;
      } catch (e) {
        if (e instanceof HttpError && e.status >= 400 && e.status < 500 && e.status !== 401) {
          await drop(m.key); // the server will never take it
          console.warn('dropped queued meal', e);
          continue;
        }
        break; // offline: try again later, keep order
      }
    }
    return sent;
  })().finally(() => (flushing = null));
  return flushing;
}
