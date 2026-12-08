import { api } from '../api.js';
import { h, toast } from '../ui.js';
import { start } from '../main.js';

export function loginScreen() {
  const name = h('input', { placeholder: '이름', autocomplete: 'username', autocapitalize: 'off' });
  const pw = h('input', { placeholder: '비밀번호', type: 'password', autocomplete: 'current-password' });
  const submit = async (e) => {
    e.preventDefault();
    try {
      await api('/login', { method: 'POST', json: { name: name.value.trim(), password: pw.value } });
      await start();
    } catch (err) {
      toast(err.status === 401 ? '이름이나 비밀번호가 달라요' : '서버에 연결할 수 없어요');
    }
  };
  return h('form', { class: 'login', onsubmit: submit },
    h('div', { class: 'logo big' }, 'calmate'),
    h('p', { class: 'pen sub' }, '둘이 같이 먹고, 같이 조절해요'),
    name, pw,
    h('button', { class: 'pill' }, '시작하기'));
}
