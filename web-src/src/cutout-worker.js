// Runs u2netp in a worker so the ~20MB of WASM memory goes away when the
// worker is terminated (WebAssembly memory never shrinks inside a page).
import * as ort from 'onnxruntime-web/wasm';
import wasmUrl from 'onnxruntime-web/ort-wasm-simd-threaded.wasm?url';

ort.env.wasm.wasmPaths = { wasm: wasmUrl };
// One thread: measured no faster with more (u2netp is small), and ORT's
// nested thread workers hang inside a module worker.
ort.env.wasm.numThreads = 1;

let session;
self.onmessage = async ({ data: { model, x, size } }) => {
  try {
    session ||= await ort.InferenceSession.create(model, { executionProviders: ['wasm'] });
    const out = await session.run({ [session.inputNames[0]]: new ort.Tensor('float32', x, [1, 3, size, size]) });
    const m = new Float32Array(out[session.outputNames[0]].data);
    self.postMessage({ m }, [m.buffer]);
  } catch (e) {
    self.postMessage({ error: String(e) });
  }
};
