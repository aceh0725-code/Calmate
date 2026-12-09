// Which build this page is (from the VERSION file at build time) and a way to force the newest one.
declare const __APP_VERSION__: string;
export const APP_VERSION = __APP_VERSION__;

/** The server's version once asked ('' until then or when unreachable); stale = the app on this phone is older. */
export const ver = $state({ server: '' });
export const stale = () => !!ver.server && ver.server !== APP_VERSION;
export async function checkVersion() {
  const v = await fetch('/api/version', { cache: 'no-store' }).then((r) => (r.ok ? r.text() : ''), () => '');
  if (v) ver.server = v.trim();
}

/** Drops the service worker and its app-shell cache (the 90 MB dish model stays), then reloads. */
export async function hardRefresh() {
  try {
    for (const r of await navigator.serviceWorker?.getRegistrations() ?? []) await r.unregister();
    for (const k of await caches.keys()) if (k !== 'calmate-ai') await caches.delete(k);
  } catch {}
  location.reload();
}
