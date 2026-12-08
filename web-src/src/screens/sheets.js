import { api } from '../api.js';
import { S, render, reloadMe } from '../store.js';
import { h, sheet, toast } from '../ui.js';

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
        toast('1~10000 사이로 입력해 주세요');
      }
    },
  },
  h('h3', null, '하루 목표 칼로리'),
  h('p', { class: 'hint' }, '친구 목표도 같이 정할 수 있어요'),
  h('label', null, h('span', null, S.me.name, ' (나)'), mine, 'kcal'),
  theirs && h('label', null, h('span', null, S.me.friend.name), theirs, 'kcal'),
  h('button', { class: 'pill' }, '저장')));
}

export function menuSheet() {
  return sheet((close) => h('div', { class: 'form' },
    h('h3', null, S.me.name),
    h('p', { class: 'hint' }, S.me.friend ? `${S.me.friend.name} 님과 함께해요` : '아직 묶인 친구가 없어요'),
    h('button', { class: 'row', onclick: () => { close(); goalSheet(); } }, '목표 칼로리 설정'),
    h('button', {
      class: 'row danger',
      onclick: async () => {
        await api('/logout', { method: 'POST' }).catch(() => {});
        location.hash = '#/';
        location.reload();
      },
    }, '로그아웃')));
}
