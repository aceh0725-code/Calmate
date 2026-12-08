// CalJimi 好友-style screen: two linked cards (me / friend), the friend's meal
// list or today's reactions, and a row of reaction buttons.
import { api } from '../api.js';
import { S, dayData, loadDay, render } from '../store.js';
import { h, icon, weekStrip, toast, kcalOf, nameOf, mealLabel, macro, REACTIONS, reactionOf, reactionIcon } from '../ui.js';
import { stickerOf } from './home.js';
import { goalSheet } from './sheets.js';

export function friendScreen() {
  const f = S.me.friend;
  if (!f) {
    return h('main', { class: 'friend' },
      h('header', { class: 'top' }, h('div', { class: 'logo' }, '함께')),
      h('div', { class: 'empty pen' }, '아직 묶인 친구가 없어요', h('small', null, 'NAS에서 calmate pair 나 친구 를 실행하면 묶여요')),
      bar());
  }
  const mine = dayData(S.me.id, S.day);
  const theirs = dayData(f.id, S.day);
  if (!mine) loadDay(S.me.id, S.day);
  if (!theirs) loadDay(f.id, S.day);
  const meals = theirs?.meals || [];
  const reacts = [...(theirs?.reactions || []).map((r) => ({ ...r, to: f })), ...(mine?.reactions || []).map((r) => ({ ...r, to: S.me }))]
    .sort((a, b) => b.at - a.at);

  const person = (who, d, goal, cls) => {
    const kcal = Math.round(d?.total_kcal || 0);
    return h('div', { class: `pcard ${cls}${kcal > goal ? ' over' : ''}` },
      h('div', { class: 'avatar', html: icon.user }),
      h('b', null, who),
      h('div', { class: 'pk' }, h('span', { class: 'pen' }, kcal), ` / ${goal} kcal`),
      h('div', { class: 'meter' }, h('i', { style: `width:${Math.min(100, (kcal / goal) * 100)}%` })));
  };

  return h('main', { class: 'friend' },
    h('header', { class: 'top' },
      h('div', { class: 'logo' }, '함께'),
      h('button', { class: 'chip-btn', onclick: goalSheet }, '목표 설정')),
    weekStrip(S.day, S.today, (k) => { S.day = k; render(); }),
    h('section', { class: 'pair' },
      person('나', mine, S.me.kcal_goal, 'me'),
      h('div', { class: 'chain', html: icon.link }),
      person(f.name, theirs, f.kcal_goal, 'them')),
    h('div', { class: 'tabs' },
      tab('meals', `${f.name}의 식사`), tab('reactions', '반응 기록')),
    S.ftab === 'meals'
      ? (meals.length
        ? h('div', { class: 'list' }, meals.map(row))
        : h('div', { class: 'empty pen' }, '아직 기록이 없어요', h('small', null, '콕 찔러서 알려 줄까요?')))
      : (reacts.length
        ? h('div', { class: 'list' }, reacts.map(reactRow))
        : h('div', { class: 'empty pen' }, '아직 반응이 없어요', h('small', null, '그날 주고받은 반응만 보여요'))),
    h('div', { class: 'react-bar' }, REACTIONS.map((r) =>
      h('button', { class: 'react', onclick: () => send(r, f) }, reactionIcon(r), h('small', null, r.label)))),
    h('a', { class: 'add-for', href: '#/capture/friend' }, `+ ${f.name} 대신 기록하기`),
    bar());
}

function tab(k, label) {
  return h('button', { class: S.ftab === k ? 'on' : '', onclick: () => { S.ftab = k; render(); } }, label);
}

function row(m) {
  const name = nameOf(m);
  return h('a', { class: 'mrow', href: `#/meal/${m.id}` },
    h('div', { class: 'thumb' }, stickerOf(m)),
    h('div', { class: 'mtext' },
      h('b', { class: 'pen' }, name || mealLabel(m.meal_type)),
      h('small', null, `${mealLabel(m.meal_type)} · 탄 ${macro(m, 'carb')} · 단 ${macro(m, 'protein')} · 지 ${macro(m, 'fat')}`)),
    h('div', { class: 'mk' }, m.items.length ? `${kcalOf(m)} kcal` : '입력 전'));
}

function reactRow(r) {
  const x = reactionOf(r.kind);
  const from = r.from === S.me.id ? '내가' : `${S.me.friend.name}이(가)`;
  const to = r.to.id === S.me.id ? '나에게' : `${r.to.name}에게`;
  const t = new Date(r.at * 1000);
  return h('div', { class: 'mrow' }, reactionIcon(x),
    h('div', { class: 'mtext' }, h('b', null, `${from} ${to} '${x?.label ?? r.kind}'`)),
    h('div', { class: 'mk' }, `${t.getHours()}:${String(t.getMinutes()).padStart(2, '0')}`));
}

async function send(r, f) {
  try {
    await api('/reactions', { method: 'POST', json: { to: f.id, day: S.day, kind: r.kind } });
    toast(`${f.name}에게 '${r.label}' 보냈어요`);
    S.ftab = 'reactions';
    await loadDay(f.id, S.day, true);
  } catch {
    toast('보내지 못했어요');
  }
}

function bar() {
  return h('nav', { class: 'bar' },
    h('a', { class: 'ibtn', href: '#/', 'aria-label': '나의 기록', html: icon.note }),
    h('a', { class: 'plus', href: '#/capture', 'aria-label': '기록하기', html: icon.plus }),
    h('a', { class: 'ibtn on', href: '#/friend', 'aria-label': '친구', html: icon.friends }));
}
