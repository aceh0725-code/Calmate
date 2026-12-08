import { api } from '../api.js';
import { S, render, reloadMe } from '../store.js';
import { h, sheet, toast } from '../ui.js';
import { t, lang, setLang, LANGS } from '../i18n.js';

/** CalJimi-style: set my goal and my friend's goal in one place. */
export function goalSheet() {
  const mine = h('input', { type: 'number', inputmode: 'numeric', value: S.me.kcal_goal });
  const theirs = S.me.friend && h('input', { type: 'number', inputmode: 'numeric', value: S.me.friend.kcal_goal });
  return sheet((close) => h('form', {
    class: 'form',
    onsubmit: async (e) => {
      e.preventDefault();
      try {
        const set = (id, el, old) => +el.value !== old && api(`/users/${id}/goal`, { method: 'PUT', json: { kcal_goal: +el.value } });
        await set(S.me.id, mine, S.me.kcal_goal);
        if (theirs) await set(S.me.friend.id, theirs, S.me.friend.kcal_goal);
        await reloadMe();
        render();
        close();
      } catch {
        toast(t('goalRange'));
      }
    },
  },
  h('h3', null, t('goalTitle')),
  h('p', { class: 'hint' }, t('goalHint')),
  h('label', null, h('span', null, S.me.name, t('meSuffix')), mine, 'kcal'),
  theirs && h('label', null, h('span', null, S.me.friend.name), theirs, 'kcal'),
  h('button', { class: 'pill' }, t('save'))));
}

export function menuSheet() {
  return sheet((close) => h('div', { class: 'form' },
    h('h3', null, S.me.name),
    h('p', { class: 'hint' }, S.me.friend ? t('withFriend', { name: S.me.friend.name }) : t('noFriend')),
    h('button', { class: 'row', onclick: () => { close(); goalSheet(); } }, t('goalMenu')),
    langSwitch(close),
    h('button', {
      class: 'row danger',
      onclick: async () => {
        await api('/logout', { method: 'POST' }).catch(() => {});
        location.hash = '#/';
        location.reload();
      },
    }, t('logout'))));
}

/** 한국어 · 中文 toggle; re-renders the app in place. */
export function langSwitch(after) {
  return h('div', { class: 'lang' }, LANGS.map(([k, label]) =>
    h('button', { type: 'button', class: k === lang ? 'on' : '', onclick: () => { setLang(k); after?.(); render(); } }, label)));
}
