<!--
  nosh-style detail: pastel background taken from the sticker, sticker in a
  dashed ring, handwritten name, kcal, nutrient grid, the memo as a paper note.
-->
<script module lang="ts">
  const tints = new Map<number, string>(); // meal id -> pastel, computed once per meal
</script>

<script lang="ts">
  import { S, findMeal, loadDay, friendOf, me } from '../store.svelte.ts';
  import { openSheet } from '../sheet.svelte.ts';
  import { icon, kcalOf, nameOf, mealLabel, macro } from '../ui.ts';
  import { t } from '../i18n.svelte.ts';
  import Sticker from '../lib/Sticker.svelte';
  import MoreSheet from '../sheets/More.svelte';
  import EditSheet from '../sheets/Edit.svelte';
  import type { Meal, NutrientKey } from '../types.ts';

  let { id }: { id: number } = $props();
  const found = $derived(findMeal(id));
  $effect(() => {
    if (found) return;
    // Opened directly: load today's days for both of us and look again.
    loadDay(me().id, S.day);
    for (const f of me().friends) loadDay(f.id, S.day);
  });

  let img = $state<HTMLImageElement>();
  let bg = $state(tints.get(id) || '');
  /** Soft pastel from the sticker's average colour. */
  function pick() {
    if (!img) return;
    const c = document.createElement('canvas');
    c.width = c.height = 8;
    const g = c.getContext('2d', { willReadFrequently: true })!;
    g.drawImage(img, 0, 0, 8, 8);
    const p = g.getImageData(0, 0, 8, 8).data;
    let r = 0, gg = 0, b = 0, n = 0;
    for (let i = 0; i < p.length; i += 4) if (p[i + 3] > 200) { r += p[i]; gg += p[i + 1]; b += p[i + 2]; n++; }
    if (!n) return;
    const mix = (v: number) => Math.round(v / n * 0.18 + 255 * 0.82);
    bg = `rgb(${mix(r)},${mix(gg)},${mix(b)})`;
    tints.set(id, bg);
  }
  $effect(() => {
    if (!img || bg) return;
    if (img.complete && img.naturalWidth) pick();
    else img.addEventListener('load', pick, { once: true });
  });

  // '–' when no item has the value (typed by hand, or not in the DB).
  const num = (m: Meal, k: NutrientKey, unit: string) => (m.items.some((i) => i[k] != null) ? `${macro(m, k)}${unit}` : '–');
  const NUTRI: [NutrientKey, string][] = [['carb', 'g'], ['protein', 'g'], ['fat', 'g'], ['fiber', 'g'], ['sugar', 'g'], ['sodium', 'mg']];
</script>

{#if !found}
  <main class="detail"><p class="pen center">{t('loading')}</p></main>
{:else}
  {@const { meal: m, uid, day } = found}
  {@const name = nameOf(m)}
  <main class="detail" style={bg ? `--tint:${bg}` : ''}>
    <header class="top">
      <button class="ibtn" aria-label={t('back')} onclick={() => history.back()}>{@html icon.back}</button>
      <span class="top-title">{uid === me().id ? '' : t('whose', { name: friendOf(uid)?.nickname ?? '' })}{mealLabel(m.meal_type)}</span>
      <button class="ibtn" aria-label={t('more')} onclick={() => openSheet(MoreSheet, { m, uid, day })}>{@html icon.more}</button>
    </header>
    <div class="ring"><Sticker meal={m} bind:img /></div>
    <h1 class="pen dname" class:dim={!name}>{name || t('noName')}</h1>
    <div class="dkcal pen">{kcalOf(m)} kcal</div>
    <div class="nutri">
      {#each NUTRI as [k, unit] (k)}
        <div><small>{t(k)}</small><b class="pen">{num(m, k, unit)}</b></div>
      {/each}
    </div>
    {#if m.note}<div class="memo big pen">{m.note}</div>{/if}
    <button class="pill edit" onclick={() => openSheet(EditSheet, { m, uid, day })}><i>{@html icon.edit}</i>{t('edit')}</button>
  </main>
{/if}
