// nosh-style home: week strip, spiral notebook card with today's total,
// two-column sticker grid with handwritten names, + pill at the bottom.
import { api, stickerUrl, photoUrl } from '../api.js';
import { S, dayData, loadDay, render } from '../store.js';
import { h, img, icon, navBar, weekStrip, kcalOf, nameOf, mealLabel, macro, sheet, toast } from '../ui.js';
import { goalSheet, menuSheet } from './sheets.js';
import { t } from '../i18n.js';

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
      h('div', { class: 'top-right' },
        h('a', { class: 'ibtn', href: '#/history', 'aria-label': t('hist.title'), html: icon.calendar }),
        h('button', { class: 'ibtn', 'aria-label': t('menu'), onclick: menuSheet, html: icon.user }))),
    weekStrip(S.day, S.today, (k) => { S.day = k; render(); }),
    h('section', { class: 'book' },
      h('button', { class: 'book-label', onclick: goalSheet }, t('kcalLabel'), h('i', { html: icon.chevron })),
      h('div', { class: `book-total pen${over ? ' over' : ''}` }, h('b', null, total), h('span', null, `/${goal}`)),
      h('div', { class: 'book-macros' },
        ['carb', 'protein', 'fat'].map((k) =>
          h('span', null, t(k), ' ', h('b', null, meals.reduce((t, m) => t + macro(m, k), 0)), 'g'))),
      meals.length || local.length
        ? h('div', { class: 'grid' }, local.map(localCard), meals.map(card))
        : h('div', { class: 'empty pen' }, h('div', { class: 'empty-plate' }), t('empty'), h('small', null, t('emptyHint')))),
    d && bodyLog(d),
    navBar('mine', S.me.incoming.length));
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
    h('div', { class: 'kcal' }, m.items.length ? `${kcalOf(m)} kcal` : t('notEntered')));
}

function localCard(m) {
  return h('div', { class: 'card local' },
    h('div', { class: 'pic' }, m.stickerUrl ? img(m.stickerUrl, 'st') : h('div', { class: 'ph' }, img(m.photoUrl))),
    h('div', { class: 'name pen' }, nameOf(m) || mealLabel(m.meal_type)),
    h('div', { class: 'kcal' }, t('uploading')));
}

const CUP = 250; // ml per cup; eight cups a day
async function putBody(d, json) {
  const old = { water_ml: d.water_ml, weight: d.weight };
  Object.assign(d, json.weight === 0 ? { ...json, weight: null } : json);
  render();
  try {
    Object.assign(d, await api(`/body/${d.day}`, { method: 'PUT', json }));
  } catch {
    Object.assign(d, old);
    render();
    toast(t('saveFail'));
  }
}

/** Water cups (tap to fill up to that cup, tap the last full one to empty it) and weight. */
function bodyLog(d) {
  const n = Math.round((d.water_ml || 0) / CUP);
  return h('section', { class: 'body-log' },
    h('div', { class: 'water' },
      h('span', null, t('water')),
      h('div', { class: 'cups' }, [...Array(8)].map((_, i) =>
        h('button', { class: `cup${i < n ? ' on' : ''}`, 'aria-label': `${(i + 1) * CUP}ml`,
          onclick: () => putBody(d, { water_ml: (i + 1 === n ? i : i + 1) * CUP }), html: icon.cup }))),
      h('small', null, `${d.water_ml || 0}ml`)),
    h('button', { class: 'weight', onclick: () => weightSheet(d) },
      d.weight ? h('span', null, t('weight'), ' ', h('b', { class: 'pen' }, d.weight), 'kg') : t('weight.add')));
}

function weightSheet(d) {
  const input = h('input', { type: 'number', inputmode: 'decimal', step: 'any', min: 0, max: 400, value: d.weight ?? '' });
  return sheet((close) => h('form', {
    class: 'form',
    onsubmit: (e) => { e.preventDefault(); close(); putBody(d, { weight: +input.value || 0 }); },
  },
  h('h3', null, t('weight.title')),
  h('p', { class: 'hint' }, t('weight.hint')),
  h('label', null, h('span', null, t('weight')), input, 'kg'),
  h('button', { class: 'pill' }, t('save'))));
}
