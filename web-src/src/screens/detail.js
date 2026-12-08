// nosh-style detail: pastel background taken from the sticker, sticker in a
// dashed ring, handwritten name, kcal, nutrient grid, the memo as a paper note.
import { api } from '../api.js';
import { S, findMeal, loadDay, render } from '../store.js';
import { h, icon, sheet, toast, kcalOf, nameOf, mealLabel, macro, MEAL_TYPES } from '../ui.js';
import { stickerOf } from './home.js';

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
    if (S.me.friend) loadDay(S.me.friend.id, S.day);
    return h('main', { class: 'detail' }, h('p', { class: 'pen center' }, '불러오는 중…'));
  }
  const { meal: m, uid, day } = found;
  const st = stickerOf(m);
  const bg = tint(id, st.tagName === 'IMG' ? st : st.querySelector('img'));
  const whose = uid === S.me.id ? '' : `${S.me.friend?.name ?? '친구'}의 `;
  const name = nameOf(m);
  const num = (k, unit = 'g') => `${macro(m, k)}${unit}`;

  return h('main', { class: 'detail', style: bg ? `--tint:${bg}` : '' },
    h('header', { class: 'top' },
      h('button', { class: 'ibtn', 'aria-label': '뒤로', onclick: () => history.back(), html: icon.back }),
      h('span', { class: 'top-title' }, `${whose}${mealLabel(m.meal_type)}`),
      h('button', { class: 'ibtn', 'aria-label': '더보기', onclick: () => moreSheet(m, uid, day), html: icon.more })),
    h('div', { class: 'ring' }, st),
    h('h1', { class: `pen dname${name ? '' : ' dim'}` }, name || '이름을 적어 주세요'),
    h('div', { class: 'dkcal pen' }, `${kcalOf(m)} kcal`),
    h('div', { class: 'nutri' },
      [['탄수', num('carb')], ['단백', num('protein')], ['지방', num('fat')]].map(([l, v]) =>
        h('div', null, h('small', null, l), h('b', { class: 'pen' }, v)))),
    m.note && h('div', { class: 'memo big pen' }, m.note),
    h('button', { class: 'pill edit', onclick: () => editSheet(m, uid, day) }, h('i', { html: icon.edit }), '고치기'));
}

function moreSheet(m, uid, day) {
  return sheet((close) => h('div', { class: 'form' },
    h('button', {
      class: 'row danger',
      onclick: async () => {
        if (!confirm('이 식사를 지울까요? 되돌릴 수 없어요.')) return;
        await api(`/meals/${m.id}`, { method: 'DELETE' });
        close();
        await loadDay(uid, day, true);
        history.back();
      },
    }, '삭제')));
}

function editSheet(m, uid, day) {
  let type = m.meal_type;
  const rows = h('div', { class: 'items' });
  const addRow = (i = {}) => rows.append(h('div', { class: 'item' },
    h('input', { class: 'label', placeholder: '음식 이름', value: i.label ?? '' }),
    h('input', { class: 'kc', type: 'number', inputmode: 'decimal', placeholder: 'kcal', value: i.kcal ?? '' }),
    ...['carb', 'protein', 'fat'].map((k, n) =>
      h('input', { class: k, type: 'number', inputmode: 'decimal', placeholder: ['탄', '단', '지'][n], value: i[k] ?? '' })),
    h('button', { type: 'button', class: 'x', onclick: (e) => e.currentTarget.parentElement.remove(), html: icon.close })));
  (m.items.length ? m.items : [{}]).forEach(addRow);
  const chips = h('div', { class: 'chips' }, MEAL_TYPES.map(([k, l]) =>
    h('button', { type: 'button', class: k === type ? 'on' : '', onclick: (e) => { type = k; [...chips.children].forEach((c) => c.classList.toggle('on', c === e.currentTarget)); } }, l)));
  const note = h('textarea', { rows: 2, maxlength: 120, placeholder: '한 줄 메모' });
  note.value = m.note;
  const val = (el, k) => (el.querySelector('.' + k).value === '' ? null : +el.querySelector('.' + k).value);

  return sheet((close) => h('form', {
    class: 'form',
    onsubmit: async (e) => {
      e.preventDefault();
      const items = [...rows.children]
        .map((r) => ({ label: r.querySelector('.label').value.trim(), grams: 0, kcal: val(r, 'kc') ?? 0, carb: val(r, 'carb'), protein: val(r, 'protein'), fat: val(r, 'fat') }))
        .filter((i) => i.label);
      try {
        await api(`/meals/${m.id}`, { method: 'PATCH', json: { items, note: note.value.trim(), meal_type: type, status: items.length ? 'confirmed' : 'pending' } });
        close();
        await loadDay(uid, day, true);
      } catch {
        toast('저장하지 못했어요');
      }
    },
  },
  h('h3', null, '음식 고치기'),
  chips, rows,
  h('button', { type: 'button', class: 'ghost', onclick: () => addRow() }, '+ 음식 추가'),
  note,
  h('button', { class: 'pill' }, '저장')));
}
