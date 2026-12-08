// Turns a picked photo file into an ImageBitmap, upright.
// 1. The browser's own decoder: JPEG, PNG, WebP, AVIF, GIF everywhere, HEIC on iPhone.
// 2. An <img>: some browsers decode a format there but not in createImageBitmap.
// 3. HEIC/HEIF (Galaxy camera "high efficiency" photos; Chrome cannot read them):
//    libheif in WASM, 490KB gzip, downloaded only the first time such a photo is picked.
import heifWasmUrl from 'libheif-js/libheif-wasm/libheif.wasm?url';

export async function decodePhoto(file) {
  try {
    return await createImageBitmap(file, { imageOrientation: 'from-image' });
  } catch {}
  try {
    return await viaImg(file);
  } catch {}
  if (await isIsoMedia(file)) return decodeHeif(file);
  throw new Error(`cannot decode ${file.type || file.name}`);
}

async function viaImg(file) {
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
async function isIsoMedia(file) {
  const b = new Uint8Array(await file.slice(4, 8).arrayBuffer());
  return String.fromCharCode(...b) === 'ftyp';
}

let heif;
async function decodeHeif(file) {
  // This build can't fetch its .wasm itself in a browser, so hand it the bytes.
  heif ||= Promise.all([import('libheif-js/libheif-wasm/libheif.js'), fetch(heifWasmUrl).then((r) => r.arrayBuffer())])
    .then(([m, wasmBinary]) => new Promise((resolve, reject) => {
      // Emscripten fills in and returns the options object itself as the module.
      const lib = { wasmBinary, onRuntimeInitialized: () => resolve(lib), onAbort: reject };
      (m.default ?? m)(lib);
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
    await new Promise((resolve, reject) => img.display(data, (d) => (d ? resolve() : reject(new Error('HEIF decode failed')))));
    return await createImageBitmap(data);
  } finally {
    for (const i of images) i.free();
  }
}
