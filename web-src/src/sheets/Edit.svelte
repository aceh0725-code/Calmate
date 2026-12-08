<script>
  import { api } from '../api.js';
  import { loadDay } from '../store.svelte.js';
  import { icon, toast, mealLabel, MEAL_KINDS } from '../ui.js';
  import { t } from '../i18n.svelte.js';
  import { sfx } from '../sound.js';
  import Chips from '../lib/Chips.svelte';
  import FoodPick from '../lib/FoodPick.svelte';

  let { close, m, uid, day } = $props();
  let type = $state(m.meal_type);
  let note = $state(m.note);
  let n = 0;
  const str = (v) => (v == null ? '' : v);
  /** Nutrients the sheet has no box for; they stay with the food. */
  const extra = (i) => ({ fiber: i.fiber ?? null, sugar: i.sugar ?? null, sodium: i.sodium ?? null });
  const row = (i = {}) => ({ key: n++, label: i.label ?? '', kcal: str(i.kcal), carb: str(i.carb), protein: str(i.protein), fat: str(i.fat),
    food_id: i.food_id ?? null, grams: i.grams ?? 0, extra: extra(i) });
  let rows = $state((m.items.length ? m.items : [{}]).map(row));

  // A pick fills one serving; typing over the name drops the link to the DB food.
  function picked(r, f) {
    r.food_id = f?.id ?? null;
    r.grams = f?.amount ?? 0;
    r.extra = f ? extra(f) : {};
    if (f) for (const k of ['kcal', 'carb', 'protein', 'fat']) r[k] = str(f[k]);
  }

  const num = (v) => (v === '' || v == null ? null : +v);
  async function submit(e) {
    e.preventDefault();
    const items = rows
      .map((r) => ({ label: r.label.trim(), grams: +r.grams || 0, food_id: +r.food_id || null, kcal: num(r.kcal) ?? 0, carb: num(r.carb), protein: num(r.protein), fat: num(r.fat), ...r.extra }))
      .filter((i) => i.label);
    try {
      await api(`/meals/${m.id}`, { method: 'PATCH', json: { items, note: note.trim(), meal_type: type, status: items.length ? 'confirmed' : 'pending' } });
      sfx('success');
      close();
      await loadDay(uid, day, true);
    } catch {
      sfx('oops');
      toast(t('saveFail'));
    }
  }
</script>

<form class="form" onsubmit={submit}>
  <h3>{t('editTitle')}</h3>
  <Chips options={MEAL_KINDS} bind:value={type} label={mealLabel} />
  <div class="items">
    {#each rows as r (r.key)}
      <div class="item">
        <FoodPick cls="label" placeholder={t('foodName')} bind:value={r.label} onpick={(f) => picked(r, f)} />
        <input class="kc" type="number" inputmode="decimal" step="any" placeholder="kcal" bind:value={r.kcal} />
        <input class="carb" type="number" inputmode="decimal" step="any" placeholder={t('carb1')} bind:value={r.carb} />
        <input class="protein" type="number" inputmode="decimal" step="any" placeholder={t('protein1')} bind:value={r.protein} />
        <input class="fat" type="number" inputmode="decimal" step="any" placeholder={t('fat1')} bind:value={r.fat} />
        <button type="button" class="x" onclick={() => (rows = rows.filter((x) => x !== r))}>{@html icon.close}</button>
      </div>
    {/each}
  </div>
  <button type="button" class="ghost" onclick={() => rows.push(row())}>{t('addFood')}</button>
  <textarea rows="2" maxlength="120" placeholder={t('note')} bind:value={note}></textarea>
  <button class="pill">{t('save')}</button>
</form>
