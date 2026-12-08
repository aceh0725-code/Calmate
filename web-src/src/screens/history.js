// History: a month calendar with each day's kcal against the goal, this week's
// bars, monthly averages and the weight line. Tapping a day opens it on home.
import { api } from '../api.js';
import { S, render } from '../store.js';
import { h, icon, navBar, parseDay, addDays, fmtDay } from '../ui.js';
import { t } from '../i18n.js';

const cache = new Map(); // `${from}:${to}` -> { at, rows }
/** Rows for a range, fetched again when older than 20 s (meals may have changed). */
export function rows(from, to) {
  const k = `${from}:${to}`;
  const c = cache.get(k);
  if (!c || (!c.loading && Date.now() - c.at > 20e3)) {
    cache.set(k, { ...c, loading: true });
    api(`/history?from=${from}&to=${to}`)
      .then((r) => { cache.set(k, { at: Date.now(), rows: r }); render(); })
      .catch(() => cache.set(k, { ...c, at: Date.now() }));
  }
  return c?.rows ? new Map(c.rows.map((r) => [r.day, r])) : null;
}

let month = null; // first day of the month shown, `YYYY-MM-01`

export function historyScreen() {
  const thisMonth = S.today.slice(0, 8) + '01';
  month ||= S.day.slice(0, 8) + '01';
  const first = parseDay(month);
  const last = new Date(first.getFullYear(), first.getMonth() + 1, 0);
  const goal = S.me.kcal_goal;
  const data = rows(month, fmtDay(last));
  const mon = addDays(parseDay(S.today), -((parseDay(S.today).getDay() + 6) % 7));
  const week = rows(fmtDay(mon), fmtDay(addDays(mon, 6)));
  const go = (n) => { month = fmtDay(new Date(first.getFullYear(), first.getMonth() + n, 1)); render(); };

  // Calendar, Monday first like the week strip.
  const cells = [];
  for (let i = 0; i < (first.getDay() + 6) % 7; i++) cells.push(h('i'));
  for (let d = 1; d <= last.getDate(); d++) {
    const k = fmtDay(new Date(first.getFullYear(), first.getMonth(), d));
    const r = data?.get(k);
    const kcal = Math.round(r?.kcal || 0);
    cells.push(h('button', {
      class: `cd${k === S.today ? ' today' : ''}${kcal ? (kcal > goal ? ' over' : ' ok') : ''}`,
      disabled: k > S.today,
      onclick: () => { S.day = k; location.hash = '#/'; },
    }, h('b', null, d), h('small', null, kcal || (r?.meals ? '·' : ''))));
  }

  const logged = data ? [...data.values()].filter((r) => r.kcal > 0) : [];
  const avg = logged.length ? Math.round(logged.reduce((a, r) => a + r.kcal, 0) / logged.length) : 0;
  const over = logged.filter((r) => r.kcal > goal).length;

  return h('main', { class: 'history' },
    h('header', { class: 'top' },
      h('button', { class: 'ibtn', 'aria-label': t('back'), onclick: () => { location.hash = '#/'; }, html: icon.back }),
      h('span', { class: 'top-title' }, t('hist.title')),
      h('a', { class: 'chip-btn', href: '#/report' }, t('rep.title'))),
    h('section', { class: 'book cal' },
      h('div', { class: 'cal-head' },
        h('button', { class: 'ibtn', 'aria-label': '<', onclick: () => go(-1), html: icon.back }),
        h('b', { class: 'pen' }, t('hist.month', { y: first.getFullYear(), m: first.getMonth() + 1 })),
        h('button', { class: 'ibtn', 'aria-label': '>', disabled: month >= thisMonth, onclick: () => go(1), html: icon.chevron })),
      h('div', { class: 'cal-grid' }, [1, 2, 3, 4, 5, 6, 0].map((i) => h('small', null, t('dow')[i])), cells),
      h('div', { class: 'stats' },
        stat(t('hist.avg'), avg ? `${avg}` : '–', 'kcal'),
        stat(t('hist.days'), logged.length, t('hist.dayUnit')),
        stat(t('hist.over'), over, t('hist.dayUnit')))),
    h('section', { class: 'book' }, h('div', { class: 'book-label' }, t('hist.week')), weekBars(mon, week, goal)),
    h('section', { class: 'book' }, h('div', { class: 'book-label' }, t('hist.weight')), weightStats(), weightLine(data)),
    navBar('history', S.me.incoming.length));
}

const stat = (label, v, unit) => h('div', null, h('small', null, label), h('b', { class: 'pen' }, v), h('span', null, unit));

/** Seven bars, Monday to Sunday, with the goal as a dashed line. */
function weekBars(mon, week, goal) {
  const vals = [...Array(7)].map((_, i) => Math.round(week?.get(fmtDay(addDays(mon, i)))?.kcal || 0));
  const top = Math.max(goal * 1.25, ...vals);
  const W = 300, H = 120, bw = 22, gap = W / 7;
  const y = (v) => H - (v / top) * H;
  const svg = `<svg viewBox="0 -14 ${W} ${H + 32}" class="chart">
    ${vals.map((v, i) => {
      const x = i * gap + (gap - bw) / 2;
      return `<rect x="${x}" y="${y(v)}" width="${bw}" height="${H - y(v)}" rx="7" class="${v > goal ? 'over' : 'ok'}"/>` +
        (v ? `<text x="${x + bw / 2}" y="${y(v) - 4}" class="v">${v}</text>` : '') +
        `<text x="${x + bw / 2}" y="${H + 14}" class="d">${t('dow')[(i + 1) % 7]}</text>`;
    }).join('')}
    <line x1="0" x2="${W}" y1="${y(goal)}" y2="${y(goal)}" class="goal"/>
  </svg>`;
  return h('div', { html: svg });
}

/** CalJimi-style: first ever, now, target, and change so far. */
function weightStats() {
  const all = rows('2000-01-01', S.today);
  const ws = all ? [...all.values()].filter((r) => r.weight) : [];
  if (!ws.length && !S.me.weight_goal) return null;
  const first = ws[0]?.weight, now = ws[ws.length - 1]?.weight, goal = S.me.weight_goal;
  const d = first != null ? Math.round((now - first) * 10) / 10 : null;
  const cell = (l, v) => h('div', null, h('small', null, l), h('b', { class: 'pen' }, v ?? '–'), h('span', null, v == null ? '' : 'kg'));
  return h('div', { class: 'stats w5' },
    cell(t('w.start'), first), cell(t('w.now'), now), cell(t('w.goal'), goal),
    cell(t('w.change'), d == null ? null : `${d > 0 ? '+' : ''}${d}`),
    cell(t('w.left'), goal && now ? Math.round((now - goal) * 10) / 10 : null));
}

/** The month's weights as a line with the first and last values. */
function weightLine(data) {
  const pts = data ? [...data.values()].filter((r) => r.weight) : [];
  if (!pts.length) return h('p', { class: 'hint' }, t('hist.noWeight'));
  const ws = pts.map((r) => r.weight);
  const lo = Math.min(...ws) - 0.5, hi = Math.max(...ws) + 0.5;
  const W = 300, H = 90;
  const x = (r) => 10 + ((+r.day.slice(8) - 1) / 30) * (W - 20);
  const y = (w) => 8 + (1 - (w - lo) / (hi - lo)) * (H - 16);
  const line = pts.map((r) => `${x(r)},${y(r.weight)}`).join(' ');
  const a = pts[0], b = pts[pts.length - 1];
  const diff = Math.round((b.weight - a.weight) * 10) / 10;
  return h('div', null,
    h('div', { html: `<svg viewBox="0 0 ${W} ${H}" class="chart"><polyline points="${line}" class="wline"/>
      ${pts.map((r) => `<circle cx="${x(r)}" cy="${y(r.weight)}" r="3.5" class="wdot"/>`).join('')}</svg>` }),
    h('div', { class: 'wsum' }, h('span', { class: 'pen' }, `${b.weight}kg`),
      pts.length > 1 && h('small', null, `${diff > 0 ? '+' : ''}${diff}kg`)));
}
