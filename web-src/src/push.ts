// Web Push: the phone subscribes through the service worker and gives the
// server its endpoint. iPhone needs the app added to the home screen first.
import { api } from './api.ts';
import { lang } from './i18n.svelte.ts';

const supported = () => 'serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window;
const ios = () => /iphone|ipad|ipod/i.test(navigator.userAgent);

async function subscription() {
  const reg = await navigator.serviceWorker.getRegistration();
  return reg?.pushManager.getSubscription();
}

/** 'on' | 'off' | 'denied' | 'ios' (not on the home screen) | 'unsupported' */
export async function pushState(): Promise<'on' | 'off' | 'denied' | 'ios' | 'unsupported'> {
  if (!supported()) return ios() ? 'ios' : 'unsupported';
  if (Notification.permission === 'denied') return 'denied';
  return Notification.permission === 'granted' && (await subscription()) ? 'on' : 'off';
}

const send = (sub: PushSubscription) => api('/push/subscribe', { method: 'POST', json: { ...sub.toJSON(), lang: lang() } });

/** Must run from a tap: browsers only ask for permission on a user gesture. */
export async function enablePush() {
  if ((await Notification.requestPermission()) !== 'granted') return false;
  const reg = await navigator.serviceWorker.ready;
  const { key } = await api<{ key: string }>('/push/key');
  const raw = Uint8Array.from(atob(key.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0));
  const sub = (await reg.pushManager.getSubscription()) || (await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: raw }));
  await send(sub);
  return true;
}

export async function disablePush() {
  const sub = await subscription();
  if (!sub) return;
  await api('/push/unsubscribe', { method: 'POST', json: { endpoint: sub.endpoint } }).catch(() => {});
  await sub.unsubscribe();
}

/** After sign-in or a language change: this phone's subscription follows the current user and language. */
export async function syncPush() {
  if (!supported() || Notification.permission !== 'granted') return;
  const sub = await subscription().catch(() => null);
  if (sub) await send(sub).catch(() => {});
}

/** On sign-out the phone stops getting this user's notifications. */
export async function dropPush() {
  if (!supported()) return;
  const sub = await subscription().catch(() => null);
  if (sub) await api('/push/unsubscribe', { method: 'POST', json: { endpoint: sub.endpoint } }).catch(() => {});
}
