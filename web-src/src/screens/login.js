// CalJimi-style account screen: id + password, or sign up with a nickname too.
// No email: a forgotten password is reset by the admin on the NAS.
import { api } from '../api.js';
import { render } from '../store.js';
import { h, toast } from '../ui.js';
import { start } from '../main.js';
import { t } from '../i18n.js';
import { sfx } from '../sound.js';
import { langSwitch } from './sheets.js';

let signingUp = false;

export function loginScreen() {
  const id = h('input', { placeholder: t('loginId'), autocomplete: 'username', autocapitalize: 'off', spellcheck: 'false', maxlength: 20 });
  const nick = signingUp && h('input', { placeholder: t('nickname'), autocomplete: 'nickname', maxlength: 20 });
  const pw = h('input', { placeholder: t('password'), type: 'password', autocomplete: signingUp ? 'new-password' : 'current-password' });
  const submit = async (e) => {
    e.preventDefault();
    const name = id.value.trim().toLowerCase();
    try {
      if (signingUp) {
        const problem = !/^[a-z0-9_]{3,20}$/.test(name) ? 'su.badId' : !nick.value.trim() ? 'su.badNick' : pw.value.length < 8 ? 'su.shortPw' : null;
        if (problem) return toast(t(problem));
        await api('/signup', { method: 'POST', json: { name, nickname: nick.value.trim(), password: pw.value } });
      } else {
        await api('/login', { method: 'POST', json: { name, password: pw.value } });
      }
      signingUp = false;
      await start();
    } catch (err) {
      sfx('oops');
      toast(err.status === 401 ? t('loginFail') : err.status === 409 ? t('su.taken') : err.status === 400 ? t('su.badId') : t('noServer'));
    }
  };
  const flip = () => {
    signingUp = !signingUp;
    render();
  };
  return h('form', { class: 'login', onsubmit: submit },
    h('div', { class: 'logo big' }, 'calmate'),
    h('p', { class: 'pen sub' }, t('tagline')),
    id, nick, pw,
    h('button', { class: 'pill' }, signingUp ? t('signup') : t('start')),
    h('button', { type: 'button', class: 'link', onclick: flip }, signingUp ? t('haveAccount') : t('newHere')),
    !signingUp && h('p', { class: 'forgot' }, t('forgot')),
    langSwitch());
}
