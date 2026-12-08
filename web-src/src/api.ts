export class HttpError extends Error {
  status: number;
  constructor(status: number, msg: string) {
    super(msg);
    this.status = status;
  }
}

type Options = RequestInit & { json?: unknown };

/** fetch('/api'+path); `json` sends a JSON body. 401 calls `onAuthLost`. */
export async function api<T = unknown>(path: string, { json, ...opt }: Options = {}): Promise<T> {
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
  return r.headers.get('content-type')?.includes('json') ? r.json() : (null as T);
}

api.onAuthLost = null as (() => void) | null;

export const photoUrl = (id: number) => `/api/meals/${id}/photo`;
export const stickerUrl = (id: number) => `/api/meals/${id}/sticker`;
