// On-device dish recognition: Chinese-CLIP ViT-B/16 (int8, ~90 MB) compares the
// photo with the label texts the laptop encoded ahead of time (text.bin). The
// files sit on the NAS (data_dir/ai, not in git); the model downloads on the
// first photo and stays in the 'calmate-ai' cache. The NAS runs the same model
// (server/src/clip.rs) when the phone couldn't and the laptop is off.
import { api } from './api.ts';
import type { Food } from './types.ts';

export interface Guess { zh: string; food: Food; p: number }

const IN = 224, DIM = 512, IDLE_MS = 30000;
const MEAN = [0.48145466, 0.4578275, 0.40821073];
const STD = [0.26862954, 0.26130258, 0.27577711];
const CACHE = 'calmate-ai';
/** Below this score the top guess isn't filled in on its own (chips still show). */
export const SURE = 0.25;

/** The whole photo and five 60% crops (corners, centre) squashed to 224², as CHW floats. */
export function crops(img: ImageBitmap): Float32Array {
  const c = document.createElement('canvas');
  c.width = c.height = IN;
  const g = c.getContext('2d', { willReadFrequently: true })!;
  g.imageSmoothingQuality = 'high';
  const { width: w, height: h } = img, cw = w * 0.6, ch = h * 0.6;
  const boxes = [[0, 0, w, h], [0, 0, cw, ch], [w - cw, 0, cw, ch], [0, h - ch, cw, ch], [w - cw, h - ch, cw, ch], [(w - cw) / 2, (h - ch) / 2, cw, ch]];
  const n = IN * IN, x = new Float32Array(boxes.length * 3 * n);
  boxes.forEach(([sx, sy, sw, sh], b) => {
    g.drawImage(img, sx, sy, sw, sh, 0, 0, IN, IN);
    const px = g.getImageData(0, 0, IN, IN).data;
    for (let i = 0; i < n; i++) for (let k = 0; k < 3; k++) x[(b * 3 + k) * n + i] = (px[i * 4 + k] / 255 - MEAN[k]) / STD[k];
  });
  c.width = c.height = 0;
  return x;
}

/** A file from the cache, else downloaded (with progress) and cached. */
async function cached(url: string, progress?: (pct: number) => void): Promise<ArrayBuffer> {
  const cache = await caches.open(CACHE);
  const hit = await cache.match(url);
  if (hit) return hit.arrayBuffer();
  const r = await fetch(url, { credentials: 'same-origin' });
  if (!r.ok || !r.body) throw new Error(`${url}: ${r.status}`);
  const total = +(r.headers.get('content-length') || 0);
  const parts: Uint8Array[] = [];
  let got = 0;
  for (const reader = r.body.getReader(); ;) {
    const { done, value } = await reader.read();
    if (done) break;
    parts.push(value);
    got += value.length;
    if (total) progress?.(Math.floor((got / total) * 100));
  }
  const blob = new Blob(parts as BlobPart[]);
  await cache.put(url, new Response(blob));
  return blob.arrayBuffer();
}

let labels: Promise<{ zh: string; food: Food | null }[]> | null = null;
let text: Promise<Float32Array> | null = null;

/** Labels with their foods (learned corrections included) and their text features. */
function load() {
  labels ||= api<{ labels: { zh: string; food: Food | null }[] }>('/ai/dishes').then((d) => d.labels).catch((e) => { labels = null; throw e; });
  text ||= cached('/api/ai/files/text.bin').then((b) => {
    const h = new Uint16Array(b), f = new Float32Array(h.length);
    for (let i = 0; i < h.length; i++) f[i] = half(h[i]);
    return f;
  }).catch((e) => { text = null; throw e; });
  return Promise.all([labels, text]);
}

function half(h: number) {
  const e = (h >> 10) & 31, m = h & 1023, s = h & 0x8000 ? -1 : 1;
  return e === 0 ? s * m * 2 ** -24 : e === 31 ? (m ? NaN : s * Infinity) : s * (1 + m / 1024) * 2 ** (e - 15);
}

let worker: Worker | null = null, idle: ReturnType<typeof setTimeout> | undefined;
async function features(x: Float32Array, progress?: (pct: number) => void): Promise<Float32Array> {
  clearTimeout(idle);
  // The model goes to a fresh worker only; a warm one already holds its session.
  const model = worker ? '' : await cached('/api/ai/files/clip.onnx', progress);
  const w = (worker ||= new Worker(new URL('./ort-worker.ts', import.meta.url), { type: 'module' }));
  return new Promise((res, rej) => {
    w.onmessage = ({ data }: MessageEvent<{ m?: Float32Array; error?: string }>) => {
      idle = setTimeout(() => { worker?.terminate(); worker = null; }, IDLE_MS);
      data.error ? rej(new Error(data.error)) : res(data.m!);
    };
    w.onerror = (e) => { w.terminate(); worker = null; rej(e); };
    const msg = { model, x, dims: [x.length / (3 * IN * IN), 3, IN, IN], gpu: false };
    w.postMessage(msg, model ? [x.buffer, model as ArrayBuffer] : [x.buffer]);
  });
}

/** Top 5 dishes for the crops: per label, the best softmax(100·cos) over crops. */
export async function guess(x: Float32Array, progress?: (pct: number) => void): Promise<Guess[]> {
  const [ls, t] = await load();
  const f = await features(x, progress);
  const n = ls.length, best = new Float32Array(n);
  for (let c = 0; c < f.length / DIM; c++) {
    const v = f.subarray(c * DIM, (c + 1) * DIM);
    const norm = Math.hypot(...v) || 1;
    const logit = new Float32Array(n);
    let max = -Infinity, sum = 0;
    for (let j = 0; j < n; j++) {
      let d = 0;
      for (let k = 0; k < DIM; k++) d += v[k] * t[j * DIM + k];
      logit[j] = (100 * d) / norm;
      max = Math.max(max, logit[j]);
    }
    for (let j = 0; j < n; j++) sum += logit[j] = Math.exp(logit[j] - max);
    for (let j = 0; j < n; j++) best[j] = Math.max(best[j], logit[j] / sum);
  }
  return [...best.keys()].sort((a, b) => best[b] - best[a]).filter((j) => ls[j].food).slice(0, 5)
    .map((j) => ({ zh: ls[j].zh, food: ls[j].food!, p: best[j] }));
}
