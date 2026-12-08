// CalJimi 好友-style screen: two linked cards (me / friend), the friend's meal
// list or our reactions, and a row of reaction buttons. With several friends,
// a row of name chips on top picks whose cards are shown.
import { api } from '../api.js';
import { S, dayData, loadDay, render, curFriend, friendOf, pickFriend } from '../store.js';
import { h, icon, navBar, weekStrip, toast, kcalOf, nameOf, mealLabel, macro, REACTIONS, reactionOf, reactionLabel, reactionIcon } from '../ui.js';
import { t } from '../i18n.js';
import { stickerOf } from './home.js';
import { goalSheet } from './sheets.js';
import { sfx } from '../sound.js';

export function friendScreen() {
  const f = curFriend();
  const addBtn = h('a', { class: `ibtn${S.me.incoming.length ? ' dot' : ''}`, href: '#/friends', 'aria-label': t('fr.add'), html: icon.userPlus });
  if (!f) {
    return h('main', { class: 'friend' },
      h('header', { class: 'top' }, h('div', { class: 'logo' }, t('together')), addBtn),
      h('a', { class: 'empty pen', href: '#/friends' }, t('noFriend'), h('small', null, t('noFriendHint')),
        h('span', { class: 'pill small' }, t('fr.add'))),
      navBar('friend', S.me.incoming.length));
  }
  const mine = dayData(S.me.id, S.day);
  const theirs = dayData(f.id, S.day);
  if (!mine) loadDay(S.me.id, S.day);
  if (!theirs) loadDay(f.id, S.day);
  const meals = theirs?.meals || [];
  // Only what the two of us sent each other.
  const reacts = [
    ...(theirs?.reactions || []).filter((r) => r.from === S.me.id).map((r) => ({ ...r, to: f })),
    ...(mine?.reactions || []).filter((r) => r.from === f.id).map((r) => ({ ...r, to: null })),
  ].sort((a, b) => b.at - a.at);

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
      h('div', { class: 'logo' }, t('together')),
      h('div', { class: 'top-right' }, h('button', { class: 'chip-btn', onclick: goalSheet }, t('setGoal')), addBtn)),
    S.me.friends.length > 1 && h('div', { class: 'fpick' }, S.me.friends.map((x) =>
      h('button', { class: x.id === f.id ? 'on' : '', onclick: () => pickFriend(x.id) }, x.nickname))),
    weekStrip(S.day, S.today, (k) => { S.day = k; render(); }),
    h('section', { class: 'pair' },
      person(t('me'), mine, S.me.kcal_goal, 'me'),
      h('div', { class: 'chain', html: icon.link }),
      person(f.nickname, theirs, f.kcal_goal, 'them')),
    h('div', { class: 'tabs' },
      tab('meals', t('friendMeals', { name: f.nickname })), tab('reactions', t('reactLog'))),
    S.ftab === 'meals'
      ? (meals.length
        ? h('div', { class: 'list' }, meals.map(row))
        : h('div', { class: 'empty pen' }, t('noRecord'), h('small', null, t('noRecordHint'))))
      : (reacts.length
        ? h('div', { class: 'list' }, reacts.map(reactRow))
        : h('div', { class: 'empty pen' }, t('noReact'), h('small', null, t('noReactHint')))),
    h('div', { class: 'react-bar' }, REACTIONS.filter((r) => r.kind !== 'poke' || !meals.length).map((r) =>
      h('button', { class: 'react', onclick: () => send(r, f) }, reactionIcon(r), h('small', null, reactionLabel(r.kind))))),
    h('a', { class: 'add-for', href: `#/capture/${f.id}` }, t('recordFor', { name: f.nickname })),
    navBar('friend', S.me.incoming.length));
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
      h('small', null, `${mealLabel(m.meal_type)} · ${t('carb1')} ${macro(m, 'carb')} · ${t('protein1')} ${macro(m, 'protein')} · ${t('fat1')} ${macro(m, 'fat')}`)),
    h('div', { class: 'mk' }, m.items.length ? `${kcalOf(m)} kcal` : t('notEntered')));
}

function reactRow(r) {
  const x = reactionOf(r.kind);
  const from = r.from === S.me.id ? t('rx.fromMe') : t('rx.fromName', { name: friendOf(r.from)?.nickname || t('someone') });
  const to = r.to ? t('rx.toName', { name: r.to.nickname }) : t('rx.toMe');
  const at = new Date(r.at * 1000);
  return h('div', { class: 'mrow' }, reactionIcon(x),
    h('div', { class: 'mtext' }, h('b', null, t('rx.line', { from, to, label: reactionLabel(r.kind) }))),
    h('div', { class: 'mk' }, `${at.getHours()}:${String(at.getMinutes()).padStart(2, '0')}`));
}

async function send(r, f) {
  try {
    await api('/reactions', { method: 'POST', json: { to: f.id, day: S.day, kind: r.kind } });
    sfx('cheer');
    toast(t('rx.sent', { name: f.nickname, label: reactionLabel(r.kind) }));
    S.ftab = 'reactions';
    await loadDay(f.id, S.day, true);
  } catch {
    sfx('oops');
    toast(t('rx.fail'));
  }
}
