// "Install as an app" guide, shown once on a visit opened in the browser.
// - Android/desktop Chrome, Samsung Internet, Edge: our sheet's button opens the
//   browser's own install dialog (beforeinstallprompt).
// - iPhone/iPad: Safari has no install API, so the sheet shows how:
//   Share → Add to Home Screen.
// "Later" hides it for 3 days; the menu row works any time.
import { toast } from './toast.svelte.ts';
import { t } from './i18n.svelte.ts';
import { openSheet } from './sheet.svelte.ts';
import Install from './sheets/Install.svelte';

const LATER = 'installLater';
// Chrome's install event, not in the DOM typings.
interface InstallEvent extends Event { prompt(): Promise<void>; userChoice: Promise<{ outcome: string }> }
let deferred: InstallEvent | null = null;

export const installed = () => matchMedia('(display-mode: standalone)').matches || (navigator as { standalone?: boolean }).standalone === true;
const ios = () => /iPad|iPhone|iPod/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
const snoozed = () => Date.now() - (+(localStorage.getItem(LATER) ?? 0)) < 3 * 864e5;

addEventListener('beforeinstallprompt', (e) => {
  e.preventDefault(); // we show our own sheet instead of the mini bar
  deferred = e as InstallEvent;
  if (!snoozed()) offer();
});
addEventListener('appinstalled', () => { deferred = null; });

/** On start: iPhone gets the guide (Android waits for beforeinstallprompt). */
export function initInstall() {
  if (!installed() && ios() && !snoozed()) setTimeout(offer, 1500);
}

/** The menu row: install now, or explain how. */
export function installFromMenu() {
  if (deferred || ios()) return offer(true);
  toast(t('inst.manual'));
}

let open = false;
async function offer(fromMenu = false) {
  if (open || installed()) return;
  open = true;
  const r = await openSheet(Install, { ios: ios() });
  open = false;
  if (r === 'go') {
    const p = deferred;
    deferred = null;
    p?.prompt();
    if ((await p?.userChoice)?.outcome !== 'accepted') localStorage.setItem(LATER, String(Date.now()));
  } else if (r === 'later' && !fromMenu) {
    localStorage.setItem(LATER, String(Date.now()));
  }
}
