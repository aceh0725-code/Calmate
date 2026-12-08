// "Install as an app" guide, shown once on a visit opened in the browser.
// - Android/desktop Chrome, Samsung Internet, Edge: our sheet's button opens the
//   browser's own install dialog (beforeinstallprompt).
// - iPhone/iPad: Safari has no install API, so the sheet shows how:
//   Share → Add to Home Screen.
// "Later" hides it for 3 days; the menu row works any time.
import { h, sheet, icon, toast } from './ui.js';
import { t } from './i18n.js';

const LATER = 'installLater';
let deferred = null;

export const installed = () => matchMedia('(display-mode: standalone)').matches || navigator.standalone === true;
const ios = () => /iPad|iPhone|iPod/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
const snoozed = () => Date.now() - (+localStorage.getItem(LATER) || 0) < 3 * 864e5;

addEventListener('beforeinstallprompt', (e) => {
  e.preventDefault(); // we show our own sheet instead of the mini bar
  deferred = e;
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
function offer(fromMenu) {
  if (open || installed()) return;
  open = true;
  sheet((close) => {
    const later = () => { if (!fromMenu) localStorage.setItem(LATER, Date.now()); close(); };
    return h('div', { class: 'form install' },
      h('img', { class: 'inst-icon', src: '/icon-192.png', alt: '' }),
      h('h3', null, t(ios() ? 'inst.iosTitle' : 'inst.title')),
      h('p', { class: 'hint' }, t('inst.body')),
      ios()
        ? h('ol', { class: 'inst-steps' },
          h('li', null, h('i', { html: icon.share }), t('inst.ios1')),
          h('li', null, h('i', { html: icon.plus }), t('inst.ios2')),
          h('li', null, t('inst.ios3')))
        : h('button', {
          class: 'pill',
          onclick: async () => {
            const p = deferred;
            deferred = null;
            close();
            p?.prompt();
            if ((await p?.userChoice)?.outcome !== 'accepted') localStorage.setItem(LATER, Date.now());
          },
        }, t('inst.go')),
      h('button', { class: 'ghost', onclick: later }, t(ios() ? 'inst.ok' : 'inst.later')));
  }).then(() => { open = false; });
}
