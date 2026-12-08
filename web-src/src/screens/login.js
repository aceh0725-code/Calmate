import { api } from '../api.js';
import { h, toast } from '../ui.js';
import { start } from '../main.js';
import { t } from '../i18n.js';
import { langSwitch } from './sheets.js';

export function loginScreen() {
  const name = h('input', { placeholder: t('name'), autocomplete: 'username', autocapitalize: 'off' });
  const pw = h('input', { placeholder: t('password'), type: 'password', autocomplete: 'current-password' });
  const submit = async (e) => {
    e.preventDefault();
    try {
      await api('/login', { method: 'POST', json: { name: name.value.trim(), password: pw.value } });
      await start();
    } catch (err) {
      toast(err.status === 401 ? t('loginFail') : t('noServer'));
    }
  };
  return h('form', { class: 'login', onsubmit: submit },
    h('div', { class: 'logo big' }, 'calmate'),
    h('p', { class: 'pen sub' }, t('tagline')),
    name, pw,
    h('button', { class: 'pill' }, t('start')),
    langSwitch());
}
