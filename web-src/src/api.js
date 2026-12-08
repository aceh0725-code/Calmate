export class HttpError extends Error {
  constructor(status, msg) {
    super(msg);
    this.status = status;
  }
}

/**
 * fetch('/api'+path); `json` sends a JSON body. 401 calls `onAuthLost`.
 * @param {string} path
 * @param {RequestInit & { json?: any }} [options]
 */
export async function api(path, { json, ...opt } = {}) {
  if (json !== undefined) {
    opt.body = JSON.stringify(json);
    opt.headers = { 'content-type': 'application/json' };
  }
  const r = await fetch('/api' + path, { credentials: 'same-origin', ...opt });
  if (r.status === 401) api.onAuthLost?.();
  if (!r.ok) {
    let msg = r.statusText;
    try { msg = (await r.json()).error; } catch {}
    throw new HttpError(r.status, msg);
  }
  return r.headers.get('content-type')?.includes('json') ? r.json() : null;
}

/** @type {(() => void) | null} */
api.onAuthLost = null;

export const photoUrl = (id) => `/api/meals/${id}/photo`;
export const stickerUrl = (id) => `/api/meals/${id}/sticker`;
