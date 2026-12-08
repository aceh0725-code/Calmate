import './style.css';
import { api } from './api.js';
import { S, setRender, render, reloadMe, refreshLocal, sync, loadDay } from './store.js';
import { dayOf } from './ui.js';
import { loginScreen } from './screens/login.js';
import { homeScreen } from './screens/home.js';
import { friendScreen } from './screens/friend.js';
import { detailScreen } from './screens/detail.js';
import { captureScreen, stopCapture } from './screens/capture.js';

const root = document.getElementById('app');
let current = '';

function screen() {
  if (!S.me) return loginScreen();
  const [, name, arg] = location.hash.split('/');
  if (name !== 'capture') stopCapture();
  switch (name) {
    case 'friend': return friendScreen();
    case 'meal': return detailScreen(+arg);
    case 'capture': return captureScreen(arg === 'friend');
    default: return homeScreen();
  }
}

setRender(() => {
  const el = screen();
  if (el !== root.firstChild) root.replaceChildren(el);
  // Scroll to top only when the route changes, not on data refresh.
  if (location.hash !== current) {
    current = location.hash;
    window.scrollTo(0, 0);
  }
});

api.onAuthLost = () => {
  if (!S.me) return;
  S.me = null;
  render();
};

addEventListener('hashchange', render);
addEventListener('online', sync);
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState !== 'visible' || !S.me) return;
  S.today = dayOf();
  sync();
  loadDay(S.me.id, S.day, true);
  if (S.me.friend) loadDay(S.me.friend.id, S.day, true);
});

export async function start() {
  try {
    await reloadMe();
  } catch {
    S.me = null;
  }
  render();
  if (S.me) {
    await refreshLocal();
    sync();
  }
}

start();

if ('serviceWorker' in navigator && import.meta.env.PROD) {
  navigator.serviceWorker.register('/sw.js');
}
