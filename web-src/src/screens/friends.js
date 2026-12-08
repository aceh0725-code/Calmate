// Add / manage friends, laid out like CalJimi's invite sheet: an intro note,
// my invite code card (copy, share), the friend's code field and a big button.
// Below: requests waiting for me, requests I sent, and my friends.
import { api } from '../api.js';
import { S, render, reloadMe } from '../store.js';
import { h, icon, sheet, toast } from '../ui.js';
import { t } from '../i18n.js';
import { sfx } from '../sound.js';

async function act(fn, ok) {
  try {
    const r = await fn();
    if (ok) {
      sfx('success');
      toast(typeof ok === 'function' ? ok(r) : ok);
    }
  } catch (e) {
    sfx('oops');
    toast(e.status === 404 ? t('fr.noCode') : e.status === 400 ? t('fr.own') : e.status === 409 ? t('fr.already') : t('fr.fail'));
  }
  await reloadMe().catch(() => {});
  render();
}

export function friendsScreen() {
  const code = h('input', { class: 'code-in', placeholder: t('fr.input'), maxlength: 6, autocapitalize: 'characters', autocomplete: 'off', spellcheck: 'false' });
  const submit = (e) => {
    e.preventDefault();
    const c = code.value.trim().toUpperCase();
    if (c.length !== 6) return toast(t('fr.noCode'));
    act(() => api('/friends/requests', { method: 'POST', json: { code: c } }),
      (r) => (r.status === 'friends' ? t('fr.became') : t('fr.sent')));
  };
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(S.me.code);
      toast(t('fr.copied'));
    } catch {
      toast(S.me.code);
    }
  };
  const share = () => navigator.share({ text: t('fr.shareText', { code: S.me.code }) }).catch(() => {});

  const section = (title, items, build) => items.length > 0 && h('section', { class: 'flist' },
    h('h4', null, title), items.map(build));
  const person = (nickname, ...actions) => h('div', { class: 'frow' },
    h('div', { class: 'avatar sm', html: icon.user }), h('b', null, nickname), h('div', { class: 'acts' }, actions));

  return h('main', { class: 'friends' },
    h('header', { class: 'top' },
      h('button', { class: 'ibtn', 'aria-label': t('back'), onclick: () => (history.length > 1 ? history.back() : (location.hash = '#/friend')), html: icon.back }),
      h('span', { class: 'top-title' }, t('fr.title')),
      h('span', { class: 'ibtn' })),
    h('p', { class: 'intro' }, t('fr.intro')),
    h('div', { class: 'code-card' },
      h('small', null, t('fr.myCode')),
      h('div', { class: 'code-row' },
        h('b', { class: 'code pen' }, S.me.code),
        h('button', { class: 'ibtn sm', 'aria-label': t('fr.copy'), onclick: copy, html: icon.copy }),
        navigator.share && h('button', { class: 'ibtn sm', 'aria-label': t('fr.share'), onclick: share, html: icon.share }))),
    h('form', { class: 'code-form', onsubmit: submit }, code, h('button', { class: 'pill' }, t('fr.send'))),
    section(t('fr.incoming'), S.me.incoming, (q) => person(q.user.nickname,
      h('button', { class: 'mini ok', onclick: () => act(() => api(`/friends/requests/${q.id}/accept`, { method: 'POST' }), t('fr.nowFriends', { name: q.user.nickname })) }, t('fr.accept')),
      h('button', { class: 'mini', onclick: () => act(() => api(`/friends/requests/${q.id}`, { method: 'DELETE' })) }, t('fr.decline')))),
    section(t('fr.outgoing'), S.me.outgoing, (q) => person(q.user.nickname,
      h('small', null, t('fr.waiting')),
      h('button', { class: 'mini', onclick: () => act(() => api(`/friends/requests/${q.id}`, { method: 'DELETE' })) }, t('fr.cancel')))),
    h('section', { class: 'flist' },
      h('h4', null, t('fr.list')),
      S.me.friends.length
        ? S.me.friends.map((f) => person(f.nickname,
          h('button', { class: 'mini', onclick: () => unfriend(f) }, t('fr.unfriend'))))
        : h('p', { class: 'hint' }, t('fr.none'))));
}

function unfriend(f) {
  sheet((close) => h('div', { class: 'form' },
    h('p', { class: 'hint' }, t('fr.unfriendConfirm', { name: f.nickname })),
    h('button', { class: 'pill danger', onclick: () => { close(); act(() => api(`/friends/${f.id}`, { method: 'DELETE' })); } }, t('fr.unfriend'))));
}
