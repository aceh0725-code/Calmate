// Offline outbox: meals are saved here first and sent when the server is reachable
// (e.g. the iPhone's Tailscale is off). Photos and stickers stay as Blobs in IndexedDB.
import { api, HttpError } from './api.ts';
import type { NewMeal, Queued } from './types.ts';

const DB = 'calmate', STORE = 'outbox';
let dbp: Promise<IDBDatabase> | undefined;
function db(): Promise<IDBDatabase> {
  dbp ||= new Promise((res, rej) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE, { keyPath: 'key', autoIncrement: true });
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
  return dbp;
}
async function tx<T>(mode: IDBTransactionMode, fn: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const d = await db();
  return new Promise((res, rej) => {
    const t = d.transaction(STORE, mode);
    const out = fn(t.objectStore(STORE));
    t.oncomplete = () => res(out.result);
    t.onerror = () => rej(t.error);
  });
}

export const pending = () => tx<Queued[]>('readonly', (s) => s.getAll());
export const add = (m: NewMeal) => tx('readwrite', (s) => s.add({ ...m, at: Date.now() }));
const drop = (key: number) => tx('readwrite', (s) => s.delete(key));

let flushing: Promise<number> | null = null;
/** Sends everything queued; returns how many were sent. Safe to call often. */
export function flush(): Promise<number> {
  flushing ||= (async () => {
    let sent = 0;
    for (const m of await pending()) {
      try {
        const f = new FormData();
        f.append('day', m.day);
        f.append('meal_type', m.meal_type);
        if (m.owner) f.append('user', String(m.owner));
        f.append('photo', m.photo, 'photo.jpg');
        if (m.sticker) f.append('sticker', m.sticker, 'sticker');
        const r = await api<{ id: number }>('/meals', { method: 'POST', body: f });
        if (m.items?.length || m.note) {
          await api(`/meals/${r.id}`, { method: 'PATCH', json: { items: m.items, note: m.note || '', status: m.items?.length ? (m.guess ? 'review' : 'confirmed') : undefined } });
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
