// CalJimi-style helpers on the home screen: exercise log, "can I eat this?",
// food comparison and the fasting timer. All on the open nutrition DB, no paid AI.
import { api } from '../api.js';
import { S, dayData, loadDay, render, reloadMe } from '../store.js';
import { h, icon, sheet, toast } from '../ui.js';
import { t } from '../i18n.js';
import { foodPick } from '../foodpick.js';
import { sfx } from '../sound.js';

export const EXERCISES = ['walk', 'brisk', 'run', 'cycle', 'swim', 'gym', 'yoga', 'hike', 'dance', 'stairs', 'badminton', 'ball'];

/** What is left today: goal − eaten + burned. */
export function budget(d) {
  const eaten = Math.round(d?.total_kcal || 0), burned = Math.round(d?.burned || 0);
  return { eaten, burned, left: S.me.kcal_goal - eaten + burned };
}

export function exerciseSheet() {
  let kind = 'walk';
  const min = h('input', { type: 'number', inputmode: 'numeric', min: 1, max: 600, value: 30 });
  const kinds = h('div', { class: 'chips wrap' }, EXERCISES.map((k) =>
    h('button', { type: 'button', class: k === kind ? 'on' : '', onclick: (e) => { kind = k; [...kinds.children].forEach((c) => c.classList.toggle('on', c === e.currentTarget)); } }, t('ex.' + k))));
  const d = dayData(S.me.id, S.day);
  const list = (d?.exercises || []).map((e) => h('div', { class: 'exrow' },
    h('span', null, t('ex.' + e.kind), h('small', null, ` ${e.minutes}${t('min')}`)), h('b', null, `−${Math.round(e.kcal)} kcal`),
    h('button', { type: 'button', class: 'x', 'aria-label': t('delete'), html: icon.close, onclick: async (ev) => {
      ev.currentTarget.parentNode.remove();
      await api(`/exercises/${e.id}`, { method: 'DELETE' }).catch(() => toast(t('saveFail')));
      loadDay(S.me.id, S.day, true);
    } })));
  return sheet((close) => h('form', {
    class: 'form',
    onsubmit: async (e) => {
      e.preventDefault();
      try {
        const r = await api('/exercises', { method: 'POST', json: { day: S.day, kind, minutes: +min.value } });
        sfx('success');
        toast(t('ex.done', { kcal: r.kcal }));
        close();
        loadDay(S.me.id, S.day, true);
      } catch {
        sfx('oops');
        toast(t('ex.bad'));
      }
    },
  },
  h('h3', null, t('ex.title')),
  list.length > 0 && h('div', { class: 'exlist' }, list),
  kinds,
  h('label', null, h('span', null, t('ex.minutes')), min, t('min')),
  h('p', { class: 'hint' }, t('ex.hint')),
  h('button', { class: 'pill' }, t('ex.add'))));
}

const r1 = (v) => (v == null ? '–' : Math.round(v * 10) / 10);

/** Search a food and see at once whether it fits in what is left today. */
export function canEatSheet() {
  const { left } = budget(dayData(S.me.id, S.day));
  const out = h('div', { class: 'verdict-box' }, h('p', { class: 'hint' }, t('can.hint', { left })));
  let food = null, k = 1;
  const show = () => {
    if (!food) return;
    const kcal = Math.round(food.kcal * k), after = left - kcal;
    const ok = after >= 0;
    out.replaceChildren(...[
      h('div', { class: `verdict ${ok ? 'ok' : 'no'}` },
        h('b', { class: 'pen' }, t(ok ? 'can.yes' : 'can.no')),
        h('span', null, ok ? t('can.after', { n: after }) : t('can.over', { n: -after }))),
      h('div', { class: 'chips' }, [0.5, 1, 1.5, 2].map((x) =>
        h('button', { type: 'button', class: x === k ? 'on' : '', onclick: () => { k = x; show(); } }, `×${x}`))),
      h('p', { class: 'hint' }, `${food.name} ${Math.round(food.amount * k)}${food.unit} · ${kcal} kcal`),
      food.sodium * k > 1000 && h('p', { class: 'warn' }, t('can.salty', { mg: Math.round(food.sodium * k) })),
      !ok && kcal / 2 <= left && h('p', { class: 'hint' }, t('can.half')),
    ].filter(Boolean));
  };
  const input = h('input', { placeholder: t('can.placeholder') });
  return sheet(() => h('div', { class: 'form' },
    h('h3', null, t('can.title')),
    foodPick(input, (f) => { food = f; k = 1; show(); }),
    out));
}

const NUTRIENTS = [['kcal', 'kcal'], ['carb', 'g'], ['protein', 'g'], ['fat', 'g'], ['fiber', 'g'], ['sugar', 'g'], ['sodium', 'mg']];

/** Two foods side by side, one serving each; the lighter value is marked. */
export function compareSheet() {
  const picked = [null, null];
  const table = h('div', { class: 'cmp' });
  const draw = () => {
    const [a, b] = picked;
    if (!a || !b) return table.replaceChildren(h('p', { class: 'hint' }, t('cmp.hint')));
    table.replaceChildren(
      h('div', { class: 'cmp-row head' }, h('span'), h('b', null, a.name), h('b', null, b.name)),
      h('div', { class: 'cmp-row' }, h('span', null, t('cmp.serving')), h('i', null, `${a.amount}${a.unit}`), h('i', null, `${b.amount}${b.unit}`)),
      ...NUTRIENTS.map(([k, unit]) => {
        const x = a[k], y = b[k];
        // Less is "better" except protein and fiber.
        const more = k === 'protein' || k === 'fiber';
        const win = x == null || y == null || x === y ? 0 : (x < y) !== more ? 1 : 2;
        return h('div', { class: 'cmp-row' }, h('span', null, k === 'kcal' ? t('cmp.kcal') : t(k)),
          h('i', { class: win === 1 ? 'win' : '' }, `${r1(x)}${unit}`), h('i', { class: win === 2 ? 'win' : '' }, `${r1(y)}${unit}`));
      }));
  };
  draw();
  const pick = (i) => foodPick(h('input', { placeholder: t(i ? 'cmp.b' : 'cmp.a') }), (f) => { picked[i] = f; draw(); });
  return sheet(() => h('div', { class: 'form' }, h('h3', null, t('cmp.title')), h('div', { class: 'cmp-in' }, pick(0), h('b', null, 'VS'), pick(1)), table));
}

export const FASTS = [14, 16, 18, 20];

/** Seconds fasted so far and the goal, or null when not fasting. */
export function fasting() {
  if (!S.me.fast_start) return null;
  const done = Date.now() / 1000 - S.me.fast_start, goal = S.me.fast_hours * 3600;
  return { done, goal, left: Math.max(0, goal - done) };
}

export const hm = (s) => `${Math.floor(s / 3600)}:${String(Math.floor((s % 3600) / 60)).padStart(2, '0')}`;

export function fastSheet() {
  const f = fasting();
  const set = async (json, close) => {
    try {
      await api('/me/settings', { method: 'PUT', json });
      await reloadMe();
      sfx(json.fast ? 'pop' : 'success');
      close();
      render();
    } catch {
      toast(t('saveFail'));
    }
  };
  if (f) {
    const end = new Date((S.me.fast_start + S.me.fast_hours * 3600) * 1000);
    const C = 2 * Math.PI * 52;
    return sheet((close) => h('div', { class: 'form center' },
      h('h3', null, t('fast.on', { h: S.me.fast_hours })),
      h('div', { class: 'fast-big', html: `<svg viewBox="0 0 120 120"><circle cx="60" cy="60" r="52" class="bg"/><circle cx="60" cy="60" r="52" class="fg" stroke-dasharray="${Math.min(1, f.done / f.goal) * C} ${C}"/></svg>` }),
      h('b', { class: 'pen fast-time' }, f.left ? hm(f.left) : t('fast.doneShort')),
      h('p', { class: 'hint' }, f.left ? t('fast.until', { time: `${end.getHours()}:${String(end.getMinutes()).padStart(2, '0')}` }) : t('fast.done')),
      h('button', { class: 'pill', onclick: () => set({ fast: false }, close) }, t(f.left ? 'fast.stop' : 'fast.finish'))));
  }
  let hours = S.me.fast_hours;
  const chips = h('div', { class: 'chips' }, FASTS.map((x) =>
    h('button', { type: 'button', class: x === hours ? 'on' : '', onclick: (e) => { hours = x; [...chips.children].forEach((c) => c.classList.toggle('on', c === e.currentTarget)); } }, `${x}:${24 - x}`)));
  return sheet((close) => h('div', { class: 'form' },
    h('h3', null, t('fast.title')),
    h('p', { class: 'hint' }, t('fast.hint')),
    chips,
    h('button', { class: 'pill', onclick: () => set({ fast: true, fast_hours: hours, tz: -new Date().getTimezoneOffset() }, close) }, t('fast.start'))));
}
