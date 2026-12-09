// On-device cutout: u2netp (ONNX, WASM, in a worker) finds the food, then we
// bake a white-outlined transparent sticker. Loaded lazily, only when a photo is taken.
const IN = 320;
const MEAN = [0.485, 0.456, 0.406];
const STD = [0.229, 0.224, 0.225];
const IDLE_MS = 30000;

let worker: Worker | null = null, idle: ReturnType<typeof setTimeout> | undefined;
/** Runs the model in a worker that is terminated after 30 s idle (frees its WASM memory). */
function infer(model: string, x: Float32Array): Promise<Float32Array> {
  clearTimeout(idle);
  const w = (worker ||= new Worker(new URL('./ort-worker.ts', import.meta.url), { type: 'module' }));
  return new Promise((res, rej) => {
    w.onmessage = ({ data }: MessageEvent<{ m?: Float32Array; error?: string }>) => {
      idle = setTimeout(() => { worker?.terminate(); worker = null; }, IDLE_MS);
      data.error ? rej(new Error(data.error)) : res(data.m!);
    };
    w.onerror = (e) => { w.terminate(); worker = null; rej(e); };
    w.postMessage({ model: new URL(model, location.href).href, x, dims: [1, 3, IN, IN], gpu: true }, [x.buffer]);
  });
}

function canvas(w: number, h: number) {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  return c;
}

/** 320x320 foreground probability (0..1) for an image. */
type Source = ImageBitmap | HTMLImageElement;
const ctx2d = (c: HTMLCanvasElement, o?: CanvasRenderingContext2DSettings) => c.getContext('2d', o)!;

async function mask(img: Source, model: string) {
  const c = canvas(IN, IN);
  const g = ctx2d(c, { willReadFrequently: true });
  g.drawImage(img, 0, 0, IN, IN);
  const px = g.getImageData(0, 0, IN, IN).data;
  const n = IN * IN;
  const x = new Float32Array(3 * n);
  for (let i = 0; i < n; i++) {
    for (let ch = 0; ch < 3; ch++) x[ch * n + i] = (px[i * 4 + ch] / 255 - MEAN[ch]) / STD[ch];
  }
  const m = await infer(model, x);
  let lo = Infinity, hi = -Infinity;
  for (let i = 0; i < n; i++) { if (m[i] < lo) lo = m[i]; if (m[i] > hi) hi = m[i]; }
  const r = new Float32Array(n);
  for (let i = 0; i < n; i++) r[i] = (m[i] - lo) / (hi - lo || 1);
  return dropSpecks(r);
}

const EDGE = 0.35; // below this the sticker is fully transparent

/** Zeroes foreground pieces smaller than 15% of the largest one (crumbs, stray reflections). */
function dropSpecks(m: Float32Array) {
  const lab = new Int32Array(m.length);
  const areas = [0];
  const stack: number[] = [];
  for (let s = 0; s < m.length; s++) {
    if (m[s] <= EDGE || lab[s]) continue;
    const id = areas.length;
    let area = 0;
    lab[s] = id;
    stack.push(s);
    while (stack.length) {
      const p = stack.pop()!;
      area++;
      const x = p % IN;
      for (const q of [p - IN, p + IN, x ? p - 1 : -1, x < IN - 1 ? p + 1 : -1]) {
        if (q >= 0 && q < m.length && !lab[q] && m[q] > EDGE) { lab[q] = id; stack.push(q); }
      }
    }
    areas.push(area);
  }
  const min = Math.max(...areas) * 0.15;
  for (let i = 0; i < m.length; i++) if (lab[i] && areas[lab[i]] < min) m[i] = 0;
  return m;
}

/**
 * Cuts the food out of `img` (ImageBitmap/HTMLImageElement) and returns a
 * sticker: transparent background, white outline, long side `max` px.
 */
export async function makeSticker(img: Source, { model = '/models/u2netp.onnx', max = 512, outline = 0.035 } = {}) {
  const t0 = performance.now();
  const m = await mask(img, model);
  const t1 = performance.now();

  // Bounding box of the confident foreground, in 320-space.
  let x0 = IN, y0 = IN, x1 = -1, y1 = -1;
  for (let y = 0; y < IN; y++) for (let x = 0; x < IN; x++) {
    if (m[y * IN + x] > EDGE) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; }
  }
  if (x1 < 0) return null; // nothing found
  const W = img.width, H = img.height, sx = W / IN, sy = H / IN;
  const pad = 2;
  const cx = Math.max(0, (x0 - pad) * sx), cy = Math.max(0, (y0 - pad) * sy);
  const cw = Math.min(W, (x1 + 1 + pad) * sx) - cx, ch = Math.min(H, (y1 + 1 + pad) * sy) - cy;

  // Soft-edged alpha mask at 320, sharpened around 0.5.
  const mc = canvas(IN, IN);
  const mg = ctx2d(mc);
  const md = mg.createImageData(IN, IN);
  for (let i = 0; i < IN * IN; i++) {
    md.data[i * 4 + 3] = Math.max(0, Math.min(255, ((m[i] - EDGE) / 0.3) * 255));
  }
  mg.putImageData(md, 0, 0);

  const ring = Math.round(Math.max(cw, ch) * outline); // outline width in source px
  const scale = Math.min(1, (max - 4) / (Math.max(cw, ch) + 2 * ring));
  const ow = Math.round((cw + 2 * ring) * scale), oh = Math.round((ch + 2 * ring) * scale);
  const r = ring * scale;

  // Food only.
  const food = canvas(ow, oh);
  const fg = ctx2d(food);
  fg.imageSmoothingQuality = 'high';
  fg.drawImage(img, cx, cy, cw, ch, r, r, cw * scale, ch * scale);
  fg.globalCompositeOperation = 'destination-in';
  fg.drawImage(mc, cx / sx, cy / sy, cw / sx, ch / sy, r, r, cw * scale, ch * scale);

  // White silhouette, stamped around a circle to form the outline.
  const sil = canvas(ow, oh);
  const sg = ctx2d(sil);
  sg.drawImage(food, 0, 0);
  sg.globalCompositeOperation = 'source-in';
  sg.fillStyle = '#fff';
  sg.fillRect(0, 0, ow, oh);

  const out = canvas(ow, oh);
  const og = ctx2d(out);
  for (let a = 0; a < 24; a++) {
    const t = (a / 24) * Math.PI * 2;
    og.drawImage(sil, Math.cos(t) * r, Math.sin(t) * r);
  }
  og.drawImage(sil, 0, 0); // fill pin-holes inside the outline
  og.drawImage(food, 0, 0);

  // iOS Safari can't encode WebP and silently gives PNG; both are fine for the server.
  const blob = await new Promise<Blob | null>((res) => out.toBlob(res, 'image/webp', 0.85));
  if (!blob) return null;
  return { blob, width: ow, height: oh, inferMs: t1 - t0, totalMs: performance.now() - t0 };
}
