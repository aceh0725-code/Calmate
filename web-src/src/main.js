import './style.css';
import { api } from './api.js';
import { S, setRender, render, reloadMe, refreshLocal, sync, loadDay, curFriend } from './store.js';
import { dayOf } from './ui.js';
import { loginScreen } from './screens/login.js';
import { homeScreen } from './screens/home.js';
import { friendScreen } from './screens/friend.js';
import { detailScreen } from './screens/detail.js';
import { captureScreen, stopCapture } from './screens/capture.js';
import { friendsScreen } from './screens/friends.js';
import { syncPush } from './push.js';
import { initBgm } from './bgm.js';
import { initInstall } from './install.js';

const root = document.getElementById('app');
let current = '';

function screen() {
  if (!S.me) return loginScreen();
  const [, name, arg] = location.hash.split('/');
  if (name !== 'capture') stopCapture();
  switch (name) {
    case 'friend': return friendScreen();
    case 'friends': return friendsScreen();
    case 'meal': return detailScreen(+arg);
    case 'capture': return captureScreen(arg ? +arg : 0);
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
/** Pull what friends may have changed: requests, goals, both diaries. */
async function refresh() {
  if (!S.me) return;
  S.today = dayOf();
  sync();
  await reloadMe().catch(() => {});
  loadDay(S.me.id, S.day, true);
  const f = curFriend();
  if (f) loadDay(f.id, S.day, true);
  render();
}
document.addEventListener('visibilitychange', () => document.visibilityState === 'visible' && refresh());
// A push arrived while the app is open (see sw.js).
navigator.serviceWorker?.addEventListener('message', (e) => e.data?.type === 'push' && refresh());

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
    syncPush();
  }
}

start();
initBgm();
initInstall();

if ('serviceWorker' in navigator && import.meta.env.PROD) {
  navigator.serviceWorker.register('/sw.js');
}
