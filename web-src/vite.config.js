import { defineConfig } from 'vite';

export default defineConfig({
  server: { proxy: { '/api': 'http://127.0.0.1:8080' } },
  build: { target: 'es2022', assetsInlineLimit: 0 },
  // The cutout worker picks its ONNX runtime (WebGPU or CPU) at run time: dynamic imports need ES workers.
  worker: { format: 'es' },
});
