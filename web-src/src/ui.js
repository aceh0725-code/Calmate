import { t } from './i18n.js';

// Tiny DOM helpers and hand-drawn icons. No framework: screens rebuild their
// small trees; images are reused through `img()` so they never flicker.

export function h(tag, props, ...kids) {
  const el = document.createElement(tag);
  for (const k in props || {}) {
    const v = props[k];
    if (v == null || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'class') el.className = v;
    else if (k === 'style') el.style.cssText = v;
    else if (k === 'html') el.innerHTML = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  for (const kid of kids.flat(9)) if (kid != null && kid !== false) el.append(kid.nodeType ? kid : String(kid));
  return el;
}

const imgs = new Map();
/** One <img> per URL for the whole session: re-renders move it instead of re-decoding. */
export function img(src, cls = '') {
  let el = imgs.get(src);
  if (!el) {
    el = new Image();
    el.decoding = 'async';
    el.src = src;
    imgs.set(src, el);
  }
  el.className = cls;
  return el;
}

const S = (d, extra = '') =>
  `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" ${extra}>${d}</svg>`;

export const icon = {
  note: S('<rect x="5" y="3.5" width="14" height="17" rx="3"/><path d="M9 8h6M9 12h6M9 16h3"/><path d="M3 7h2M3 12h2M3 17h2"/>'),
  plus: S('<path d="M12 5v14M5 12h14"/>', 'stroke-width="2.6"'),
  friends: S('<circle cx="9" cy="9" r="3.2"/><circle cx="16.5" cy="10" r="2.6"/><path d="M3.5 19c.8-3.2 3-4.8 5.5-4.8s4.7 1.6 5.5 4.8M14.5 15c2.6-.4 4.8.9 5.8 3.8"/>'),
  close: S('<path d="M6 6l12 12M18 6L6 18"/>', 'stroke-width="2.2"'),
  album: S('<rect x="3.5" y="4.5" width="17" height="15" rx="3.5"/><circle cx="9" cy="10" r="1.8"/><path d="M4 17l5-4.5 4 3.5 3-2.5 4.5 3.5"/>'),
  back: S('<path d="M15 5l-7 7 7 7"/>', 'stroke-width="2.2"'),
  more: S('<circle cx="12" cy="5.5" r="1" fill="currentColor"/><circle cx="12" cy="12" r="1" fill="currentColor"/><circle cx="12" cy="18.5" r="1" fill="currentColor"/>'),
  chevron: S('<path d="M9 6l6 6-6 6"/>'),
  link: S('<path d="M10 14a4.5 4.5 0 006.4 0l2.6-2.6a4.5 4.5 0 00-6.4-6.4L11.5 6.1"/><path d="M14 10a4.5 4.5 0 00-6.4 0L5 12.6a4.5 4.5 0 006.4 6.4l1.1-1.1"/>', 'stroke-width="2.2"'),
  flame: S('<path d="M12 21c3.6 0 6-2.4 6-5.7 0-3.4-2.6-5.2-3.4-8.8-1.9 1.2-2.6 3.1-2.6 4.6-1-.7-1.6-1.9-1.6-3.3C8 9.6 6 12.3 6 15.3 6 18.6 8.4 21 12 21z" fill="currentColor" stroke="none"/>'),
  edit: S('<path d="M4 20h4L19 9l-4-4L4 16v4z"/><path d="M13.5 6.5l4 4"/>'),
  user: S('<circle cx="12" cy="8.5" r="3.8"/><path d="M4.5 20c1.2-3.7 4-5.6 7.5-5.6s6.3 1.9 7.5 5.6"/>'),
  userPlus: S('<circle cx="10" cy="8.5" r="3.6"/><path d="M3.5 20c1.1-3.5 3.6-5.3 6.5-5.3 1.6 0 3 .5 4.2 1.5M18.5 13v6M15.5 16h6"/>'),
  copy: S('<rect x="8.5" y="8.5" width="11" height="11" rx="2.5"/><path d="M15.5 8.5V6.5a2 2 0 00-2-2h-7a2 2 0 00-2 2v7a2 2 0 002 2h2"/>'),
  share: S('<path d="M12 15V4M8 7.5L12 4l4 3.5"/><path d="M6 11.5v6.5a2 2 0 002 2h8a2 2 0 002-2v-6.5"/>'),
  calendar: S('<rect x="4" y="5" width="16" height="15" rx="3"/><path d="M4 10h16M9 3v4M15 3v4"/>'),
  cup: S('<path d="M6 4h12l-1.6 15a2 2 0 01-2 1.8H9.6a2 2 0 01-2-1.8z"/>'),
  trash: S('<path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 12.5a1.5 1.5 0 001.5 1.5h6a1.5 1.5 0 001.5-1.5L17.5 7M10 11v6M14 11v6"/>'),
  sparkle: S('<path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"/>'),
};

// Reaction badges: own drawings, colours in the spirit of CalJimi's six.
export const REACTIONS = [
  { kind: 'cheer', color: '#ffd84d', d: '<path d="M7 11v8H4.5v-8zM7 11l3.5-6.5c1.6 0 2.4 1 2 2.6L12 10h5.2c1.2 0 2 1.1 1.7 2.2l-1.6 5.6c-.3 1-1.2 1.6-2.2 1.6H7"/>' },
  { kind: 'brag', color: '#ffb36b', d: '<ellipse cx="12" cy="15" rx="8" ry="3.5"/><path d="M5 14c.5-4 3.4-6.5 7-6.5s6.5 2.5 7 6.5M12 7.5V5.5M17.5 4l1 1.5M6.5 4l-1 1.5"/>' },
  { kind: 'hungry', color: '#9fd8ff', d: '<path d="M8 3v7a2 2 0 01-4 0V3M6 10v11M17 3c-1.7 0-3 2-3 5s1.3 4 3 4v9"/>' },
  { kind: 'date', color: '#ff9ec4', d: '<path d="M12 20s-7-4.4-7-9.5A3.8 3.8 0 0112 8a3.8 3.8 0 017 2.5C19 15.6 12 20 12 20z"/>' },
  { kind: 'over', color: '#ff7a6b', d: '<path d="M12 4l9 16H3z"/><path d="M12 10v4.5M12 17.2v.3"/>' },
  { kind: 'poke', color: '#b9e86a', d: '<path d="M9 12V5.5a1.5 1.5 0 013 0V11l5 1.2c1.4.4 2.2 1.7 1.9 3.1l-.8 3.7H10l-4-4.2c-.8-.9-.6-2.2.4-2.8.7-.4 1.6-.3 2.2.3z"/>' },
];
export const reactionOf = (kind) => REACTIONS.find((r) => r.kind === kind);
export const reactionLabel = (kind) => t('rx.' + kind);
export const reactionIcon = (r) => h('span', { class: 'rx', style: `--c:${r.color}`, html: S(r.d) });

/** Bottom bar: my diary, +, friends (red dot while a friend request waits). */
export function navBar(active, dot) {
  return h('nav', { class: 'bar' },
    h('a', { class: `ibtn${active === 'mine' || active === 'history' ? ' on' : ''}`, href: '#/', 'aria-label': t('nav.mine'), html: icon.note }),
    h('a', { class: 'plus', href: '#/capture', 'aria-label': t('nav.add'), html: icon.plus }),
    h('a', { class: `ibtn${active === 'friend' ? ' on' : ''}${dot ? ' dot' : ''}`, href: '#/friend', 'aria-label': t('nav.friend'), html: icon.friends }));
}

let toastTimer;
export function toast(msg) {
  let t = document.getElementById('toast');
  if (!t) document.body.append((t = h('div', { id: 'toast' })));
  t.textContent = msg;
  t.classList.add('on');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.remove('on'), 2200);
}

/** Bottom sheet; resolves when closed. `build(close)` returns the content. */
export function sheet(build) {
  return new Promise((resolve) => {
    const close = (v) => {
      wrap.classList.remove('on');
      setTimeout(() => wrap.remove(), 220);
      resolve(v);
    };
    const wrap = h('div', { class: 'sheet-wrap', onclick: (e) => e.target === wrap && close() },
      h('div', { class: 'sheet' }, h('div', { class: 'grab' }), build(close)));
    document.body.append(wrap);
    requestAnimationFrame(() => wrap.classList.add('on'));
  });
}


/**
 * Week strip Mon..Sun around `day`; swipe changes week. `ratio(k)`, if given, is the
 * share of the goal eaten that day, drawn as a ring round the date (red when over).
 */
export function weekStrip(day, today, onPick, ratio) {
  const d = parseDay(day);
  const mon = addDays(d, -((d.getDay() + 6) % 7));
  const cells = [];
  for (let i = 0; i < 7; i++) {
    const x = addDays(mon, i);
    const k = fmtDay(x);
    const future = k > today;
    cells.push(h('button', {
      class: `wd${k === day ? ' sel' : ''}${k === today ? ' today' : ''}`,
      disabled: future,
      onclick: () => onPick(k),
    }, h('small', null, t('dow')[x.getDay()]), h('b', null, x.getDate(), dayRing(ratio?.(k)))));
  }
  const el = h('div', { class: 'week' }, cells);
  let sx = null;
  el.addEventListener('pointerdown', (e) => (sx = e.clientX));
  el.addEventListener('pointerup', (e) => {
    if (sx == null) return;
    const dx = e.clientX - sx;
    sx = null;
    if (Math.abs(dx) < 50) return;
    const k = fmtDay(addDays(parseDay(day), dx > 0 ? -7 : 7));
    onPick(k > today ? today : k);
  });
  return el;
}

function dayRing(r) {
  if (!r) return null;
  const C = 2 * Math.PI * 16;
  return h('span', { class: `dring${r > 1 ? ' over' : ''}`, html:
    `<svg viewBox="0 0 36 36"><circle cx="18" cy="18" r="16" stroke-dasharray="${Math.min(r, 1) * C} ${C}"/></svg>` });
}

export const parseDay = (k) => new Date(+k.slice(0, 4), +k.slice(5, 7) - 1, +k.slice(8, 10));
export const addDays = (d, n) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
export const fmtDay = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
/** The user's day starts at 01:00 local time (decided 2026-12-08). */
export const dayOf = (t = new Date()) => fmtDay(new Date(t.getTime() - 3600e3));

export const MEAL_KINDS = ['breakfast', 'lunch', 'dinner', 'snack'];
export const mealLabel = (k) => t('meal.' + k);
export function mealTypeNow(t = new Date()) {
  const hr = t.getHours() + t.getMinutes() / 60;
  if (hr >= 4 && hr < 10.5) return 'breakfast';
  if (hr >= 10.5 && hr < 15) return 'lunch';
  if (hr >= 17 && hr < 21.5) return 'dinner';
  return 'snack';
}

export const kcalOf = (m) => Math.round((m.items || []).reduce((t, i) => t + (i.kcal || 0), 0));
export const nameOf = (m) => (m.items && m.items.length ? m.items.map((i) => i.label).join(', ') : '');
export const macro = (m, k) => Math.round((m.items || []).reduce((t, i) => t + (i[k] || 0), 0));

const rolled = new Map();
/**
 * A number whose digits roll like an odometer from the value last shown under
 * `key` (nosh-style: adding or deleting a meal, or changing day).
 */
export function roll(key, v) {
  const s = String(v);
  const old = String(rolled.get(key) ?? v).padStart(s.length, ' ').slice(-s.length);
  rolled.set(key, v);
  const at = (d) => `translateY(${-(d === ' ' ? 10 : +d) * (100 / 11)}%)`;
  const strips = [...s].map((c, i) => {
    const st = h('span', { class: 'strip' }, [...'0123456789 '].map((d) => h('i', null, d)));
    st.style.transform = at(old[i]);
    return { st, to: at(c) };
  });
  if (old !== s) requestAnimationFrame(() => requestAnimationFrame(() => strips.forEach(({ st, to }) => (st.style.transform = to))));
  return h('span', { class: 'roll', 'aria-label': s }, strips.map(({ st }) => h('span', { class: 'dg' }, st)));
}
