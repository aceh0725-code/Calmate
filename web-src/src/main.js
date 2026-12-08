import './style.css';
import { mount } from 'svelte';
import { api } from './api.js';
import { S, start, sync, refresh } from './store.svelte.js';
import { initBgm } from './bgm.js';
import { initInstall } from './install.js';
import { sfx } from './sound.js';
import App from './App.svelte';

api.onAuthLost = () => { S.me = null; };

addEventListener('hashchange', () => { S.route = location.hash; });
addEventListener('online', sync);
document.addEventListener('visibilitychange', () => document.visibilityState === 'visible' && refresh());
// A push arrived while the app is open (see sw.js).
navigator.serviceWorker?.addEventListener('message', (e) => { if (e.data?.type === 'push') { sfx('notify'); refresh(); } });
// Every button gives a soft tick (the shutter has its own sound).
document.addEventListener('pointerdown', (e) => {
  const b = /** @type {Element} */ (e.target).closest?.('button');
  if (b && !b.classList.contains('shutter')) sfx('tap');
}, true);

start().then(() => mount(App, { target: document.getElementById('app') }));
initBgm();
initInstall();

if ('serviceWorker' in navigator && import.meta.env.PROD) {
  navigator.serviceWorker.register('/sw.js');
}
