// nosh-style home: week strip, spiral notebook card with today's total,
// two-column sticker grid with handwritten names, + pill at the bottom.
import { api, stickerUrl, photoUrl } from '../api.js';
import { S, dayData, loadDay, render } from '../store.js';
import { rows as historyRows } from './history.js';
import { sfx } from '../sound.js';
import { budget, exerciseSheet, canEatSheet, compareSheet, fastSheet, fasting, hm } from './tools.js';
import { h, img, icon, navBar, weekStrip, kcalOf, nameOf, mealLabel, macro, sheet, toast, roll, parseDay, addDays, fmtDay } from '../ui.js';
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
    weekStrip(S.day, S.today, (k) => { S.day = k; render(); }, weekRatio(uid, goal)),
    h('section', { class: 'book' },
      h('button', { class: 'book-label', onclick: goalSheet }, t('kcalLabel'), h('i', { html: icon.chevron })),
      h('div', { class: `book-total pen${over ? ' over' : ''}` }, h('b', null, roll('home', total)), h('span', null, `/${goal}`)),
      h('div', { class: 'book-macros' },
        ['carb', 'protein', 'fat'].map((k) =>
          h('span', null, t(k), ' ', h('b', null, meals.reduce((t, m) => t + macro(m, k), 0)), 'g'))),
      meals.length || local.length
        ? h('div', { class: 'grid' }, local.map(localCard), meals.map(card))
        : h('div', { class: 'empty pen' }, h('div', { class: 'empty-art', html: BOWL }), t('empty'), h('small', null, t('emptyHint')),
          h('div', { class: 'empty-arrow', html: ARROW }))),
    d && planCard(d),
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
  return holdable(m, h('a', { class: 'card', href: `#/meal/${m.id}` },
    h('div', { class: 'pic' }, stickerOf(m), m.note && h('div', { class: 'memo pen' }, m.note)),
    h('div', { class: `name pen${name ? '' : ' dim'}` }, name || mealLabel(m.meal_type)),
    h('div', { class: 'kcal' }, m.items.length ? `${kcalOf(m)} kcal` : t('notEntered'))));
}

function localCard(m) {
  // Just saved: the sticker flies down onto the board.
  return h('div', { class: `card local${Date.now() - m.at < 1500 ? ' fly' : ''}` },
    h('div', { class: 'pic' }, m.stickerUrl ? img(m.stickerUrl, 'st') : h('div', { class: 'ph' }, img(m.photoUrl))),
    h('div', { class: 'name pen' }, nameOf(m) || mealLabel(m.meal_type)),
    h('div', { class: 'kcal' }, t('uploading')));
}

const CUP = 250; // ml per cup
/** Daily water goal: about 33 ml per kg of the latest weight (CalJimi does the same), else 2 L. */
const waterGoal = (d) => Math.min(3500, Math.max(1500, Math.round(((d.weight || d.last_weight || 0) * 33 || 2000) / CUP) * CUP));

let fastTick;
/** CalJimi-style: a half-ring gauge of what is left (goal − eaten + burned) and the helpers. */
function planCard(d) {
  const { eaten, burned, left } = budget(d);
  const total = S.me.kcal_goal + burned;
  const share = Math.min(1, eaten / total);
  const f = fasting();
  clearTimeout(fastTick);
  if (f?.left) fastTick = setTimeout(render, 30e3);
  const tool = (cls, label, onclick, extra) => h('button', { class: `tool ${cls}`, onclick }, h('i', { html: TOOL_ICONS[cls] }), h('span', null, label), extra);
  return h('section', { class: 'plan' },
    h('div', { class: 'gauge' },
      h('div', { html: `<svg viewBox="0 0 120 66"><path d="M10 60a50 50 0 01100 0" class="bg"/><path d="M10 60a50 50 0 01100 0" pathLength="100" class="fg${left < 0 ? ' over' : ''}" stroke-dasharray="${share * 100} 101"/></svg>` }),
      h('div', { class: 'gauge-mid' }, h('small', null, t(left < 0 ? 'plan.over' : 'plan.left')), h('b', { class: 'pen' }, roll('left', Math.abs(left))), h('small', null, 'kcal')),
      h('div', { class: 'gauge-side' }, h('span', null, t('plan.eaten'), h('b', null, eaten)), h('span', null, t('plan.burned'), h('b', null, burned)))),
    h('div', { class: 'tools' },
      tool('ex', t('plan.ex'), exerciseSheet),
      tool('can', t('plan.can'), canEatSheet),
      tool('cmp', t('plan.cmp'), compareSheet),
      tool(`fast${f ? ' on' : ''}`, f ? (f.left ? hm(f.left) : t('fast.doneShort')) : t('plan.fast'), fastSheet)));
}

const TOOL_ICONS = {
  ex: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="14" cy="4.5" r="1.8"/><path d="M8 21l3-6 3 2v5M6 11l3-3h4l2 3 3 1M11 15l-1-4"/></svg>',
  can: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><path d="M9.5 9.5a2.5 2.5 0 114 2c-1 .7-1.5 1.2-1.5 2.3M12 17v.2"/></svg>',
  cmp: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v16M5 20h14M5 8l-2.5 6h5zM19 8l-2.5 6h5zM5 8h14"/></svg>',
  fast: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="13" r="7.5"/><path d="M12 9v4l2.5 2M10 2.5h4"/></svg>',
};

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
      h('div', { class: 'cups' }, [...Array(waterGoal(d) / CUP)].map((_, i) =>
        h('button', { class: `cup${i < n ? ' on' : ''}`, 'aria-label': `${(i + 1) * CUP}ml`,
          onclick: () => putBody(d, { water_ml: (i + 1 === n ? i : i + 1) * CUP }), html: icon.cup }))),
      h('small', null, `${d.water_ml || 0}/${waterGoal(d)}ml`)),
    h('button', { class: 'weight', onclick: () => weightSheet(d) },
      d.weight ? h('span', null, t('weight'), ' ', h('b', { class: 'pen' }, d.weight), 'kg') : t('weight.add')));
}

function weightSheet(d) {
  const input = h('input', { type: 'number', inputmode: 'decimal', step: 'any', min: 0, max: 400, value: d.weight ?? '' });
  const goal = h('input', { type: 'number', inputmode: 'decimal', step: 'any', min: 0, max: 400, value: S.me.weight_goal ?? '' });
  return sheet((close) => h('form', {
    class: 'form',
    onsubmit: (e) => {
      e.preventDefault();
      close();
      putBody(d, { weight: +input.value || 0 });
      if ((+goal.value || null) !== S.me.weight_goal) {
        api('/me/settings', { method: 'PUT', json: { weight_goal: +goal.value || 0 } }).then(() => { S.me.weight_goal = +goal.value || null; render(); }, () => toast(t('saveFail')));
      }
    },
  },
  h('h3', null, t('weight.title')),
  h('p', { class: 'hint' }, t('weight.hint')),
  h('label', null, h('span', null, t('weight')), input, 'kg'),
  h('label', null, h('span', null, t('weight.goal')), goal, 'kg'),
  h('button', { class: 'pill' }, t('save'))));
}

/** Share of the goal per day of the shown week: the loaded day if we have it, else the history totals. */
function weekRatio(uid, goal) {
  const d = parseDay(S.day);
  const mon = addDays(d, -((d.getDay() + 6) % 7));
  const week = historyRows(fmtDay(mon), fmtDay(addDays(mon, 6)));
  return (k) => (dayData(uid, k)?.total_kcal ?? week?.get(k)?.kcal ?? 0) / goal;
}

/** nosh-style long press: the page blurs, the sticker lifts, copy and delete float beside it. */
function holdable(m, el) {
  let timer = null, sx = 0, sy = 0, held = false;
  const stop = () => clearTimeout(timer);
  el.addEventListener('pointerdown', (e) => {
    held = false;
    sx = e.clientX;
    sy = e.clientY;
    timer = setTimeout(() => { held = true; navigator.vibrate?.(12); holdMenu(m, el); }, 450);
  });
  el.addEventListener('pointermove', (e) => Math.hypot(e.clientX - sx, e.clientY - sy) > 8 && stop());
  el.addEventListener('pointerup', stop);
  el.addEventListener('pointercancel', stop);
  el.addEventListener('contextmenu', (e) => e.preventDefault());
  el.addEventListener('click', (e) => held && e.preventDefault());
  return el;
}

function holdMenu(m, el) {
  const r = el.getBoundingClientRect();
  const lifted = el.cloneNode(true);
  lifted.className = 'card held';
  lifted.style.cssText = `left:${r.left}px;top:${r.top}px;width:${r.width}px`;
  const close = () => { wrap.classList.add('out'); setTimeout(() => wrap.remove(), 200); };
  const reload = () => loadDay(S.me.id, S.day, true);
  const copy = h('button', { class: 'hold-btn', 'aria-label': t('copy'), html: icon.copy, onclick: async () => {
    close();
    try { await api(`/meals/${m.id}/copy`, { method: 'POST' }); sfx('stick'); await reload(); } catch { sfx('oops'); toast(t('saveFail')); }
  } });
  // Delete asks once more on the same button: tap again to really delete.
  const del = h('button', { class: 'hold-btn', 'aria-label': t('delete'), html: icon.trash, onclick: async () => {
    if (!del.classList.contains('sure')) { del.classList.add('sure'); del.title = t('delAgain'); toast(t('delAgain')); return; }
    close();
    try { await api(`/meals/${m.id}`, { method: 'DELETE' }); sfx('trash'); await reload(); } catch { sfx('oops'); toast(t('saveFail')); }
  } });
  const right = r.left + r.width / 2 < innerWidth / 2;
  const acts = h('div', { class: 'hold-acts', style: `top:${r.top + 8}px;${right ? `left:${r.right - 4}px` : `right:${innerWidth - r.left - 4}px`}` }, copy, del);
  const wrap = h('div', { class: 'hold', onclick: (e) => e.target === wrap && close() }, lifted, acts);
  document.body.append(wrap);
}

// Own drawings for the empty day: a smiling rice bowl, and a hand-drawn arrow to the + button.
const BOWL = `<svg viewBox="0 0 120 100" fill="none" stroke="#d9cfc4" stroke-width="3" stroke-linecap="round" stroke-linejoin="round">
  <path d="M42 22c-4-6 4-9 0-15M60 20c-4-6 4-9 0-15M78 22c-4-6 4-9 0-15" stroke-width="2.5"/>
  <path d="M22 44c0-9 17-14 38-14s38 5 38 14"/><path d="M18 46h84c0 24-18 40-42 40S18 70 18 46z" fill="#fffdf9"/>
  <path d="M46 88h28"/><circle cx="48" cy="60" r="2.4" fill="#d9cfc4"/><circle cx="72" cy="60" r="2.4" fill="#d9cfc4"/>
  <path d="M54 67c3 3 9 3 12 0"/><path d="M38 66h4M78 66h4" stroke="#f3c6bd"/></svg>`;
const ARROW = `<svg viewBox="0 0 60 120" fill="none" stroke="#d9cfc4" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
  <path d="M18 4c22 18 26 40 10 60-10 13-8 32 6 50" stroke-dasharray="1 7"/><path d="M24 104l10 10 6-14"/></svg>`;
