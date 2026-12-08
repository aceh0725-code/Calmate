import { api } from '../api.js';
import { S, render, reloadMe } from '../store.js';
import { h, sheet, toast } from '../ui.js';
import { t, lang, setLang, LANGS } from '../i18n.js';
import { pushState, enablePush, disablePush, syncPush, dropPush } from '../push.js';
import { bgmOn, setBgm } from '../bgm.js';
import { sfxOn, setSfx } from '../sound.js';
import { installed, installFromMenu } from '../install.js';

/** CalJimi-style: set my goal and my friends' goals in one place. */
export function goalSheet() {
  const mine = h('input', { type: 'number', inputmode: 'numeric', value: S.me.kcal_goal });
  const theirs = S.me.friends.map((f) => [f, h('input', { type: 'number', inputmode: 'numeric', value: f.kcal_goal })]);
  return sheet((close) => h('form', {
    class: 'form',
    onsubmit: async (e) => {
      e.preventDefault();
      try {
        const set = (id, el, old) => +el.value !== old && api(`/users/${id}/goal`, { method: 'PUT', json: { kcal_goal: +el.value } });
        await set(S.me.id, mine, S.me.kcal_goal);
        for (const [f, el] of theirs) await set(f.id, el, f.kcal_goal);
        await reloadMe();
        render();
        close();
      } catch {
        toast(t('goalRange'));
      }
    },
  },
  h('h3', null, t('goalTitle')),
  theirs.length > 0 && h('p', { class: 'hint' }, t('goalHint')),
  h('label', null, h('span', null, S.me.nickname, t('meSuffix')), mine, 'kcal'),
  theirs.map(([f, el]) => h('label', null, h('span', null, f.nickname), el, 'kcal')),
  h('button', { class: 'pill' }, t('save'))));
}

export function menuSheet() {
  const pushRow = h('button', { class: 'row', onclick: () => togglePush(pushRow) }, t('push.row'));
  showPush(pushRow);
  return sheet((close) => h('div', { class: 'form' },
    h('h3', null, S.me.nickname, h('small', { class: 'muted' }, ` @${S.me.name}`)),
    h('p', { class: 'hint' }, S.me.friends.length ? t('withFriends', { n: S.me.friends.length }) : t('noFriend')),
    h('button', { class: 'row', onclick: () => { close(); location.hash = '#/friends'; } }, t('friendsMenu')),
    h('button', { class: 'row', onclick: () => { close(); goalSheet(); } }, t('goalMenu')),
    pushRow,
    bgmRow(),
    sfxRow(),
    remindRow(),
    !installed() && h('button', { class: 'row', onclick: () => { close(); installFromMenu(); } }, t('inst.menu')),
    langSwitch(close),
    h('button', {
      class: 'row danger',
      onclick: async () => {
        await dropPush();
        await api('/logout', { method: 'POST' }).catch(() => {});
        location.hash = '#/';
        location.reload();
      },
    }, t('logout'))));
}

/** Meal reminders at 9:30, 13:00 and 19:30 when that meal isn't logged yet (needs push on). */
function remindRow() {
  const state = () => h('span', { class: `state ${S.me.remind ? 'on' : 'off'}` }, t(S.me.remind ? 'push.on' : 'push.off'));
  const row = h('button', { class: 'row', onclick: async () => {
    const on = !S.me.remind;
    try {
      await api('/me/settings', { method: 'PUT', json: { remind: on, tz: -new Date().getTimezoneOffset() } });
      S.me.remind = on;
      row.lastChild.replaceWith(state());
      if (on && (await pushState()) !== 'on') toast(t('remind.needPush'));
    } catch {
      toast(t('saveFail'));
    }
  } }, t('remind.row'), state());
  return row;
}

function sfxRow() {
  const state = () => h('span', { class: `state ${sfxOn() ? 'on' : 'off'}` }, t(sfxOn() ? 'push.on' : 'push.off'));
  const row = h('button', { class: 'row', onclick: () => { setSfx(!sfxOn()); row.lastChild.replaceWith(state()); } }, t('sfx.row'), state());
  return row;
}

function bgmRow() {
  const state = () => h('span', { class: `state ${bgmOn() ? 'on' : 'off'}` }, t(bgmOn() ? 'push.on' : 'push.off'));
  const row = h('button', { class: 'row', onclick: () => { setBgm(!bgmOn()); row.lastChild.replaceWith(state()); } }, t('bgm.row'), state());
  return row;
}

async function showPush(row) {
  const st = await pushState();
  row.dataset.state = st;
  row.replaceChildren(t('push.row'), h('span', { class: `state ${st}` }, st === 'on' ? t('push.on') : t('push.off')));
}

async function togglePush(row) {
  const st = row.dataset.state;
  if (st === 'ios' || st === 'unsupported' || st === 'denied') return toast(t('push.' + st));
  try {
    if (st === 'on') await disablePush();
    else if (!(await enablePush())) toast(t('push.denied'));
  } catch (e) {
    console.warn('push', e);
    toast(t('push.fail'));
  }
  showPush(row);
}

/** 한국어 · 中文 toggle; re-renders the app in place. */
export function langSwitch(after) {
  return h('div', { class: 'lang' }, LANGS.map(([k, label]) =>
    h('button', { type: 'button', class: k === lang ? 'on' : '', onclick: () => { setLang(k); after?.(); render(); if (S.me) syncPush(); } }, label)));
}
