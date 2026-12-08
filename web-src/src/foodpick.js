// Food name suggestions from the nutrition DB: type a name, pick a row, and
// kcal and macros for one serving fill in. `onPick(food)` also gets null when
// the name is typed over, so a stale pick is dropped.
import { api } from './api.js';
import { h } from './ui.js';

export function foodPick(input, onPick) {
  const list = h('ul', { class: 'fsug', hidden: true });
  let timer, seq = 0;
  input.setAttribute('autocomplete', 'off');
  input.addEventListener('input', () => {
    onPick(null);
    clearTimeout(timer);
    const q = input.value.trim();
    if (!q) return (list.hidden = true);
    timer = setTimeout(async () => {
      const n = ++seq;
      const foods = await api('/foods?q=' + encodeURIComponent(q)).catch(() => []);
      if (n !== seq) return;
      list.replaceChildren(...foods.map((f) => h('li', {
        // pointerdown, not click: it lands before the input's blur hides the list.
        onpointerdown: (e) => { e.preventDefault(); input.value = f.name; list.hidden = true; onPick(f); },
      }, h('span', null, f.name, f.maker && h('small', null, f.maker)), h('b', null, `${f.kcal} kcal · ${f.amount}${f.unit}`))));
      list.hidden = !foods.length;
    }, 150);
  });
  input.addEventListener('blur', () => { list.hidden = true; });
  return h('div', { class: 'fpickw' }, input, list);
}
