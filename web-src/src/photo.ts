// Turns a picked photo file into an ImageBitmap, upright.
// 1. The browser's own decoder: JPEG, PNG, WebP, AVIF, GIF everywhere, HEIC on iPhone.
// 2. An <img>: some browsers decode a format there but not in createImageBitmap.
// 3. HEIC/HEIF (Galaxy camera "high efficiency" photos; Chrome cannot read them):
//    libheif in WASM, 490KB gzip, downloaded only the first time such a photo is picked.
import heifWasmUrl from 'libheif-js/libheif-wasm/libheif.wasm?url';

export async function decodePhoto(file: File | Blob): Promise<ImageBitmap> {
  try {
    return await createImageBitmap(file, { imageOrientation: 'from-image' });
  } catch {}
  try {
    return await viaImg(file);
  } catch {}
  if (await isIsoMedia(file)) return decodeHeif(file);
  throw new Error(`cannot decode ${file.type || (file as File).name}`);
}

async function viaImg(file: Blob) {
  const url = URL.createObjectURL(file);
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    return await createImageBitmap(img);
  } finally {
    URL.revokeObjectURL(url);
  }
}

/** HEIC, HEIF and AVIF files start with an ISO BMFF 'ftyp' box. */
async function isIsoMedia(file: Blob) {
  const b = new Uint8Array(await file.slice(4, 8).arrayBuffer());
  return String.fromCharCode(...b) === 'ftyp';
}

// The bits of libheif-js used here (it ships no types).
interface HeifImage {
  is_primary(): boolean;
  get_width(): number;
  get_height(): number;
  display(data: ImageData, done: (d: ImageData | null) => void): void;
  free(): void;
}
interface Heif { HeifDecoder: new () => { decode(b: Uint8Array): HeifImage[] } }

let heif: Promise<Heif> | null = null;
async function decodeHeif(file: Blob) {
  // This build can't fetch its .wasm itself in a browser, so hand it the bytes.
  heif ||= Promise.all([import('libheif-js/libheif-wasm/libheif.js'), fetch(heifWasmUrl).then((r) => r.arrayBuffer())])
    .then(([m, wasmBinary]) => new Promise<Heif>((resolve, reject) => {
      // Emscripten fills in and returns the options object itself as the module.
      const lib = { wasmBinary, onRuntimeInitialized: () => resolve(lib as unknown as Heif), onAbort: reject };
      const init = ((m as { default?: unknown }).default ?? m) as (o: object) => void;
      init(lib);
    }));
  heif.catch(() => { heif = null; }); // a failed download may be retried with the next photo
  const lib = await heif;
  const decoder = new lib.HeifDecoder();
  const images = decoder.decode(new Uint8Array(await file.arrayBuffer()));
  try {
    if (!images.length) throw new Error('no image in HEIF file');
    const img = images.find((i) => i.is_primary()) ?? images[0];
    const width = img.get_width(), height = img.get_height();
    const data = new ImageData(width, height);
    // libheif applies the file's rotation and mirroring, so the result is upright.
    await new Promise<void>((resolve, reject) => img.display(data, (d) => (d ? resolve() : reject(new Error('HEIF decode failed')))));
    return await createImageBitmap(data);
  } finally {
    for (const i of images) i.free();
  }
}

/**
 * When the photo was taken (EXIF DateTimeOriginal, the camera's local time), or null.
 * Works for JPEG and HEIC alike: both carry a TIFF block right after "Exif\0\0".
 */
export async function takenAt(file: Blob): Promise<Date | null> {
  try {
    const b = new Uint8Array(await file.slice(0, 4 << 20).arrayBuffer());
    let i = -1;
    for (let p = 0; p < b.length - 10; p++) {
      // "Exif" + two zero bytes, then a TIFF header ("II*" or "MM*"); HEIC also names its item "Exif" elsewhere.
      if (b[p] === 0x45 && b[p + 1] === 0x78 && b[p + 2] === 0x69 && b[p + 3] === 0x66 && b[p + 4] === 0 && b[p + 5] === 0 &&
          ((b[p + 6] === 0x49 && b[p + 7] === 0x49 && b[p + 8] === 42) || (b[p + 6] === 0x4d && b[p + 7] === 0x4d && b[p + 9] === 42))) { i = p + 6; break; }
    }
    if (i < 0) return null;
    const v = new DataView(b.buffer, i);
    const le = v.getUint16(0) === 0x4949;
    const u16 = (o: number) => v.getUint16(o, le), u32 = (o: number) => v.getUint32(o, le);
    /** Value offset of `tag` in the IFD at `ifd`, or null. */
    const find = (ifd: number, tag: number): number | null => {
      for (let n = u16(ifd), e = ifd + 2; n--; e += 12) if (u16(e) === tag) return e + 8;
      return null;
    };
    const exif = find(u32(4), 0x8769);
    const at = exif && find(u32(exif), 0x9003);
    if (!at) return null;
    const s = String.fromCharCode(...b.subarray(i + u32(at), i + u32(at) + 19)); // "YYYY:MM:DD HH:MM:SS"
    const m = s.match(/^(\d{4}):(\d\d):(\d\d) (\d\d):(\d\d):(\d\d)$/);
    if (!m) return null;
    const d = new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5], +m[6]);
    // Ignore nonsense: the future, or older than a year.
    return d <= new Date() && Date.now() - d.getTime() < 366 * 864e5 ? d : null;
  } catch {
    return null;
  }
}
