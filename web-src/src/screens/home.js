// nosh-style home: week strip, spiral notebook card with today's total,
// two-column sticker grid with handwritten names, + pill at the bottom.
import { stickerUrl, photoUrl } from '../api.js';
import { S, dayData, loadDay, render } from '../store.js';
import { h, img, icon, weekStrip, kcalOf, nameOf, mealLabel, macro } from '../ui.js';
import { goalSheet, menuSheet } from './sheets.js';

export function homeScreen() {
  const uid = S.me.id;
  const d = dayData(uid, S.day);
  if (!d) loadDay(uid, S.day);
  const local = S.local.filter((m) => m.day === S.day && (m.owner || uid) === uid);
  const meals = d?.meals || [];
  const total = Math.round((d?.total_kcal || 0) + local.reduce((t, m) => t + kcalOf(m), 0));
  const goal = S.me.kcal_goal;
  const over = total > goal;

  return h('main', { class: 'home' },
    h('header', { class: 'top' },
      h('div', { class: 'logo' }, 'calmate'),
      h('button', { class: 'ibtn', 'aria-label': '메뉴', onclick: menuSheet, html: icon.user })),
    weekStrip(S.day, S.today, (k) => { S.day = k; render(); }),
    h('section', { class: 'book' },
      h('button', { class: 'book-label', onclick: goalSheet }, '칼로리(kcal)', h('i', { html: icon.chevron })),
      h('div', { class: `book-total pen${over ? ' over' : ''}` }, h('b', null, total), h('span', null, `/${goal}`)),
      h('div', { class: 'book-macros' },
        [['carb', '탄수'], ['protein', '단백'], ['fat', '지방']].map(([k, l]) =>
          h('span', null, l, ' ', h('b', null, meals.reduce((t, m) => t + macro(m, k), 0)), 'g'))),
      meals.length || local.length
        ? h('div', { class: 'grid' }, local.map(localCard), meals.map(card))
        : h('div', { class: 'empty pen' }, h('div', { class: 'empty-plate' }), '아직 먹은 게 없어요', h('small', null, '아래 + 를 눌러 첫 끼를 찍어 보세요'))),
    h('nav', { class: 'bar' },
      h('a', { class: 'ibtn on', href: '#/', 'aria-label': '나의 기록', html: icon.note }),
      h('a', { class: 'plus', href: '#/capture', 'aria-label': '기록하기', html: icon.plus }),
      h('a', { class: 'ibtn', href: '#/friend', 'aria-label': '친구', html: icon.friends })));
}

/** The sticker, or while it's still being cut out, the photo in a white frame. */
export function stickerOf(m) {
  if (m.sticker) return img(stickerUrl(m.id), 'st');
  const cutting = Date.now() / 1000 - m.created_at < 180;
  return h('div', { class: `ph${cutting ? ' cutting' : ''}` }, img(photoUrl(m.id)));
}

function card(m) {
  const name = nameOf(m);
  return h('a', { class: 'card', href: `#/meal/${m.id}` },
    h('div', { class: 'pic' }, stickerOf(m), m.note && h('div', { class: 'memo pen' }, m.note)),
    h('div', { class: `name pen${name ? '' : ' dim'}` }, name || mealLabel(m.meal_type)),
    h('div', { class: 'kcal' }, m.items.length ? `${kcalOf(m)} kcal` : '입력 전'));
}

function localCard(m) {
  return h('div', { class: 'card local' },
    h('div', { class: 'pic' }, m.stickerUrl ? img(m.stickerUrl, 'st') : h('div', { class: 'ph' }, img(m.photoUrl))),
    h('div', { class: 'name pen' }, nameOf(m) || mealLabel(m.meal_type)),
    h('div', { class: 'kcal' }, '올리는 중…'));
}
