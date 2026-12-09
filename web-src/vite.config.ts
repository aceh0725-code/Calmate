import { defineConfig, type Plugin } from 'vite';
import { existsSync, readFileSync } from 'node:fs';

// The repo's VERSION file (one level up; the Docker build copies it next to this file).
const vfile = ['VERSION', '../VERSION'].find((f) => existsSync(f));
const version = vfile ? readFileSync(vfile, 'utf8').trim() : 'dev';

/** Writes this build's /assets/ file list into sw.js, so the service worker can drop older files. */
const swAssets = (): Plugin => ({
  name: 'calmate-sw-assets',
  apply: 'build',
  generateBundle(_, bundle) {
    const list = Object.keys(bundle).filter((f) => f.startsWith('assets/')).map((f) => '/' + f).join(',');
    const sw = bundle['sw.js'];
    if (sw?.type !== 'chunk' || !sw.code.includes('__CALMATE_ASSETS__')) throw new Error('sw.js asset placeholder not found');
    sw.code = sw.code.replaceAll('__CALMATE_ASSETS__', list);
  },
});
import { svelte } from '@sveltejs/vite-plugin-svelte';

export default defineConfig({
  plugins: [svelte(), swAssets()],
  define: { __APP_VERSION__: JSON.stringify(version) },
  server: { proxy: { '/api': 'http://127.0.0.1:8080' } },
  build: {
    target: 'es2022',
    assetsInlineLimit: 0,
    rolldownOptions: {
      // The service worker is its own entry at a fixed /sw.js (its scope is the whole site).
      input: { index: 'index.html', sw: 'src/sw.ts' },
      output: { entryFileNames: (c) => (c.name === 'sw' ? 'sw.js' : 'assets/[name]-[hash].js') },
    },
  },
  // The cutout worker picks its ONNX runtime (WebGPU or CPU) at run time: dynamic imports need ES workers.
  worker: { format: 'es' },
});
