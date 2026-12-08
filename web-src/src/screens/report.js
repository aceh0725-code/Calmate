// Weekly report (nosh has one, CalJimi a daily one): the week's numbers, the
// carb/protein/fat split as a donut, and a few plain rule-based tips.
import { S, render } from '../store.js';
import { h, icon, parseDay, addDays, fmtDay } from '../ui.js';
import { t } from '../i18n.js';
import { rows } from './history.js';

let week = null; // Monday shown

export function reportScreen() {
  const monOf = (k) => { const d = parseDay(k); return fmtDay(addDays(d, -((d.getDay() + 6) % 7))); };
  const thisWeek = monOf(S.today);
  week ||= monOf(S.day);
  const sun = fmtDay(addDays(parseDay(week), 6));
  const data = rows(week, sun);
  const go = (n) => { week = fmtDay(addDays(parseDay(week), 7 * n)); render(); };
  const goal = S.me.kcal_goal;

  const days = data ? [...data.values()] : [];
  const logged = days.filter((r) => r.kcal > 0);
  const n = logged.length || 1;
  const sum = (k, list = logged) => list.reduce((a, r) => a + (r[k] || 0), 0);
  const avg = Math.round(sum('kcal') / n);
  const over = logged.filter((r) => r.kcal > goal).length;
  const burned = Math.round(sum('burned', days));
  const water = Math.round(sum('water_ml', days) / 7);
  const ws = days.filter((r) => r.weight).map((r) => r.weight);
  const wDiff = ws.length > 1 ? Math.round((ws[ws.length - 1] - ws[0]) * 10) / 10 : null;
  // Share of energy from each macro (4 / 4 / 9 kcal per gram).
  const e = { carb: sum('carb') * 4, protein: sum('protein') * 4, fat: sum('fat') * 9 };
  const eAll = e.carb + e.protein + e.fat || 1;
  const pct = (k) => Math.round((e[k] / eAll) * 100);
  const sodium = Math.round(sum('sodium') / n), sugar = Math.round(sum('sugar') / n), fiber = Math.round(sum('fiber') / n);

  const tips = [];
  if (logged.length < 4) tips.push(t('tip.log'));
  if (logged.length && avg > goal) tips.push(t('tip.over', { n: avg - goal }));
  if (logged.length >= 3 && avg < goal * 0.7) tips.push(t('tip.under'));
  if (eAll > 1 && pct('protein') < 15) tips.push(t('tip.protein', { p: pct('protein') }));
  if (eAll > 1 && pct('fat') > 35) tips.push(t('tip.fat', { p: pct('fat') }));
  if (sodium > 2000) tips.push(t('tip.sodium', { mg: sodium }));
  if (sugar > 50) tips.push(t('tip.sugar', { g: sugar }));
  if (logged.length && fiber > 0 && fiber < 15) tips.push(t('tip.fiber', { g: fiber }));
  tips.push(burned ? t('tip.moved', { kcal: burned }) : t('tip.move'));
  if (tips.length === 1 && logged.length >= 4) tips.unshift(t('tip.good'));

  const C = 2 * Math.PI * 40;
  let at = 0;
  const arcs = ['carb', 'protein', 'fat'].map((k) => {
    const len = (e[k] / eAll) * C;
    const s = `<circle cx="50" cy="50" r="40" class="d-${k}" stroke-dasharray="${len} ${C}" stroke-dashoffset="${-at}"/>`;
    at += len;
    return s;
  }).join('');

  const stat = (label, v, unit) => h('div', null, h('small', null, label), h('b', { class: 'pen' }, v), h('span', null, unit));
  const m = parseDay(week), s2 = parseDay(sun);
  return h('main', { class: 'history report' },
    h('header', { class: 'top' },
      h('button', { class: 'ibtn', 'aria-label': t('back'), onclick: () => { location.hash = '#/history'; }, html: icon.back }),
      h('span', { class: 'top-title' }, t('rep.title')),
      h('span', { class: 'ibtn' })),
    h('section', { class: 'book' },
      h('div', { class: 'cal-head' },
        h('button', { class: 'ibtn', 'aria-label': '<', onclick: () => go(-1), html: icon.back }),
        h('b', { class: 'pen' }, `${m.getMonth() + 1}.${m.getDate()} – ${s2.getMonth() + 1}.${s2.getDate()}`),
        h('button', { class: 'ibtn', 'aria-label': '>', disabled: week >= thisWeek, onclick: () => go(1), html: icon.chevron })),
      h('div', { class: 'stats' },
        stat(t('hist.avg'), logged.length ? avg : '–', 'kcal'),
        stat(t('hist.days'), logged.length, t('hist.dayUnit')),
        stat(t('hist.over'), over, t('hist.dayUnit'))),
      h('div', { class: 'stats' },
        stat(t('rep.burned'), burned, 'kcal'),
        stat(t('rep.water'), water, 'ml'),
        stat(t('rep.weight'), wDiff == null ? '–' : `${wDiff > 0 ? '+' : ''}${wDiff}`, 'kg'))),
    h('section', { class: 'book' },
      h('div', { class: 'book-label' }, t('rep.macro')),
      h('div', { class: 'donut-row' },
        h('div', { class: 'donut', html: `<svg viewBox="0 0 100 100">${eAll > 1 ? arcs : '<circle cx="50" cy="50" r="40" class="d-none"/>'}</svg>` }),
        h('div', { class: 'legend' }, ['carb', 'protein', 'fat'].map((k) =>
          h('div', null, h('i', { class: `d-${k}` }), t(k), h('b', null, `${eAll > 1 ? pct(k) : 0}%`))),
          h('small', null, t('rep.per', { na: sodium, sugar, fiber }))))),
    h('section', { class: 'book' },
      h('div', { class: 'book-label' }, t('rep.tips')),
      h('ul', { class: 'tips' }, tips.map((x) => h('li', null, x))),
      h('p', { class: 'hint small' }, t('rep.note'))));
}
