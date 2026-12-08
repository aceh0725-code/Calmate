// Runs u2netp in a worker so its WASM/GPU memory goes away when the worker is
// terminated (WebAssembly memory never shrinks inside a page).
// GPU first: WebGPU took 0.19 s per photo vs 3.1 s on the CPU (laptop Edge,
// same masks). Its runtime is a bigger one-time download (7.1 MB vs 3.8 MB gzip),
// so phones without WebGPU only fetch the CPU one.
import wasmUrl from 'onnxruntime-web/ort-wasm-simd-threaded.wasm?url';
import gpuWasmUrl from 'onnxruntime-web/ort-wasm-simd-threaded.asyncify.wasm?url';

// Only what this file uses of WebGPU and the worker scope (the DOM typings have neither).
const gpu = (navigator as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu;
const scope = self as unknown as {
  onmessage: (e: MessageEvent<{ model: string; x: Float32Array; size: number }>) => void;
  postMessage(msg: unknown, transfer?: Transferable[]): void;
};

async function open(model: string) {
  if (await gpu?.requestAdapter().catch(() => null)) {
    try {
      const ort = await import('onnxruntime-web/webgpu');
      ort.env.wasm.wasmPaths = { wasm: gpuWasmUrl };
      ort.env.wasm.numThreads = 1;
      return { ort, s: await ort.InferenceSession.create(model, { executionProviders: ['webgpu'] }) };
    } catch (e) {
      console.warn('WebGPU cutout unavailable, using the CPU', e);
    }
  }
  const ort = await import('onnxruntime-web/wasm');
  ort.env.wasm.wasmPaths = { wasm: wasmUrl };
  // One thread: measured no faster with more (u2netp is small), and ORT's
  // nested thread workers hang inside a module worker.
  ort.env.wasm.numThreads = 1;
  return { ort, s: await ort.InferenceSession.create(model, { executionProviders: ['wasm'] }) };
}

let session: Awaited<ReturnType<typeof open>> | undefined;
scope.onmessage = async ({ data: { model, x, size } }) => {
  try {
    session ||= await open(model);
    const { ort, s } = session;
    const out = await s.run({ [s.inputNames[0]]: new ort.Tensor('float32', x, [1, 3, size, size]) });
    const m = new Float32Array((await out[s.outputNames[0]].getData()) as Float32Array);
    scope.postMessage({ m }, [m.buffer]);
  } catch (e) {
    scope.postMessage({ error: String(e) });
  }
};
