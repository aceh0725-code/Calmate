// nosh-style detail: pastel background taken from the sticker, sticker in a
// dashed ring, handwritten name, kcal, nutrient grid, the memo as a paper note.
import { api } from '../api.js';
import { S, findMeal, loadDay, render, friendOf } from '../store.js';
import { h, icon, sheet, toast, kcalOf, nameOf, mealLabel, macro, MEAL_KINDS } from '../ui.js';
import { t } from '../i18n.js';
import { stickerOf } from './home.js';
import { foodPick } from '../foodpick.js';
import { sfx } from '../sound.js';

const tints = new Map();
/** Soft pastel from the sticker's average colour (computed once per meal). */
function tint(id, el) {
  if (tints.has(id)) return tints.get(id);
  const pick = () => {
    const c = h('canvas', { width: 8, height: 8 });
    const g = c.getContext('2d', { willReadFrequently: true });
    g.drawImage(el, 0, 0, 8, 8);
    const p = g.getImageData(0, 0, 8, 8).data;
    let r = 0, gg = 0, b = 0, n = 0;
    for (let i = 0; i < p.length; i += 4) if (p[i + 3] > 200) { r += p[i]; gg += p[i + 1]; b += p[i + 2]; n++; }
    if (!n) return;
    const mix = (v) => Math.round(v / n * 0.18 + 255 * 0.82);
    tints.set(id, `rgb(${mix(r)},${mix(gg)},${mix(b)})`);
    render();
  };
  if (el.tagName === 'IMG') el.complete && el.naturalWidth ? queueMicrotask(pick) : el.addEventListener('load', pick, { once: true });
  return null;
}

export function detailScreen(id) {
  const found = findMeal(id);
  if (!found) {
    // Opened directly: load today's days for both of us and look again.
    loadDay(S.me.id, S.day);
    for (const f of S.me.friends) loadDay(f.id, S.day);
    return h('main', { class: 'detail' }, h('p', { class: 'pen center' }, t('loading')));
  }
  const { meal: m, uid, day } = found;
  const st = stickerOf(m);
  const bg = tint(id, st.tagName === 'IMG' ? st : st.querySelector('img'));
  const whose = uid === S.me.id ? '' : t('whose', { name: friendOf(uid)?.nickname });
  const name = nameOf(m);
  // '–' when no item has the value (typed by hand, or not in the DB).
  const num = (k, unit = 'g') => (m.items.some((i) => i[k] != null) ? `${macro(m, k)}${unit}` : '–');

  return h('main', { class: 'detail', style: bg ? `--tint:${bg}` : '' },
    h('header', { class: 'top' },
      h('button', { class: 'ibtn', 'aria-label': t('back'), onclick: () => history.back(), html: icon.back }),
      h('span', { class: 'top-title' }, `${whose}${mealLabel(m.meal_type)}`),
      h('button', { class: 'ibtn', 'aria-label': t('more'), onclick: () => moreSheet(m, uid, day), html: icon.more })),
    h('div', { class: 'ring' }, st),
    h('h1', { class: `pen dname${name ? '' : ' dim'}` }, name || t('noName')),
    h('div', { class: 'dkcal pen' }, `${kcalOf(m)} kcal`),
    h('div', { class: 'nutri' },
      [[t('carb'), num('carb')], [t('protein'), num('protein')], [t('fat'), num('fat')],
        [t('fiber'), num('fiber')], [t('sugar'), num('sugar')], [t('sodium'), num('sodium', 'mg')]].map(([l, v]) =>
        h('div', null, h('small', null, l), h('b', { class: 'pen' }, v)))),
    m.note && h('div', { class: 'memo big pen' }, m.note),
    h('button', { class: 'pill edit', onclick: () => editSheet(m, uid, day) }, h('i', { html: icon.edit }), t('edit')));
}

function moreSheet(m, uid, day) {
  return sheet((close) => h('div', { class: 'form' },
    h('button', {
      class: 'row danger',
      onclick: async () => {
        if (!confirm(t('delConfirm'))) return;
        await api(`/meals/${m.id}`, { method: 'DELETE' });
        sfx('trash');
        close();
        await loadDay(uid, day, true);
        history.back();
      },
    }, t('delete'))));
}

function editSheet(m, uid, day) {
  let type = m.meal_type;
  const rows = h('div', { class: 'items' });
  const addRow = (i = {}) => {
    const row = h('div', { class: 'item', 'data-food': i.food_id, 'data-grams': i.grams, 'data-extra': JSON.stringify(extra(i)) },
      h('input', { class: 'kc', type: 'number', inputmode: 'decimal', step: 'any', placeholder: 'kcal', value: i.kcal ?? '' }),
      ...['carb', 'protein', 'fat'].map((k, n) =>
        h('input', { class: k, type: 'number', inputmode: 'decimal', step: 'any', placeholder: t(['carb1', 'protein1', 'fat1'][n]), value: i[k] ?? '' })),
      h('button', { type: 'button', class: 'x', onclick: () => row.remove(), html: icon.close }));
    // A pick fills one serving; typing over the name drops the link to the DB food.
    row.prepend(foodPick(h('input', { class: 'label', placeholder: t('foodName'), value: i.label ?? '' }), (f) => {
      row.dataset.food = f?.id ?? '';
      row.dataset.grams = f?.amount ?? 0;
      row.dataset.extra = JSON.stringify(f ? extra(f) : {});
      if (f) for (const k of ['kcal', 'carb', 'protein', 'fat']) row.querySelector(k === 'kcal' ? '.kc' : '.' + k).value = f[k] ?? '';
    }));
    rows.append(row);
  };
  (m.items.length ? m.items : [{}]).forEach(addRow);
  const chips = h('div', { class: 'chips' }, MEAL_KINDS.map((k) =>
    h('button', { type: 'button', class: k === type ? 'on' : '', onclick: (e) => { type = k; [...chips.children].forEach((c) => c.classList.toggle('on', c === e.currentTarget)); } }, mealLabel(k))));
  const note = h('textarea', { rows: 2, maxlength: 120, placeholder: t('note') });
  note.value = m.note;
  const val = (el, k) => (el.querySelector('.' + k).value === '' ? null : +el.querySelector('.' + k).value);

  return sheet((close) => h('form', {
    class: 'form',
    onsubmit: async (e) => {
      e.preventDefault();
      const items = [...rows.children]
        .map((r) => ({ label: r.querySelector('.label').value.trim(), grams: +r.dataset.grams || 0, food_id: +r.dataset.food || null, kcal: val(r, 'kc') ?? 0, carb: val(r, 'carb'), protein: val(r, 'protein'), fat: val(r, 'fat'), ...JSON.parse(r.dataset.extra || '{}') }))
        .filter((i) => i.label);
      try {
        await api(`/meals/${m.id}`, { method: 'PATCH', json: { items, note: note.value.trim(), meal_type: type, status: items.length ? 'confirmed' : 'pending' } });
        sfx('success');
        close();
        await loadDay(uid, day, true);
      } catch {
        sfx('oops');
        toast(t('saveFail'));
      }
    },
  },
  h('h3', null, t('editTitle')),
  chips, rows,
  h('button', { type: 'button', class: 'ghost', onclick: () => addRow() }, t('addFood')),
  note,
  h('button', { class: 'pill' }, t('save'))));
}

/** Nutrients the edit sheet has no box for; they stay with the food. */
const extra = (i) => ({ fiber: i.fiber ?? null, sugar: i.sugar ?? null, sodium: i.sodium ?? null });
