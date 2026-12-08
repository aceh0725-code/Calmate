<!--
  nosh-style detail: pastel background taken from the sticker, sticker in a
  dashed ring, handwritten name, kcal, nutrient grid, the memo as a paper note.
-->
<script module lang="ts">
  const tints = new Map<number, string>(); // meal id -> pastel, computed once per meal
</script>

<script lang="ts">
  import { S, findMeal, loadDay, friendOf, me } from '../store.svelte.ts';
  import { api } from '../api.ts';
  import { toast } from '../toast.svelte.ts';
  import { sfx } from '../sound.ts';
  import { openLazy } from '../sheet.svelte.ts';
  import { SHEETS } from '../lazy.ts';
  import { icon, kcalOf, nameOf, mealLabel, macro } from '../ui.ts';
  import { t } from '../i18n.svelte.ts';
  import Sticker from '../lib/Sticker.svelte';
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
  /** The AI's guess is right as it is. */
  async function confirm(m: Meal, uid: number, day: string) {
    try {
      await api(`/meals/${m.id}`, { method: 'PATCH', json: { status: 'confirmed' } });
      sfx('success');
      await loadDay(uid, day, true);
    } catch {
      sfx('oops');
      toast(t('saveFail'));
    }
  }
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
      <button class="ibtn" aria-label={t('more')} onclick={() => openLazy(SHEETS.more, { m, uid, day })}>{@html icon.more}</button>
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
    {#if m.status === 'review'}<p class="ai-note">{t('aiGuess')}</p>{/if}
    <div class="acts">
      {#if m.status === 'review'}<button class="pill" onclick={() => confirm(m, uid, day)}>{t('aiRight')}</button>{/if}
      <button class="pill edit" onclick={() => openLazy(SHEETS.edit, { m, uid, day })}><i>{@html icon.edit}</i>{t('edit')}</button>
    </div>
  </main>
{/if}

<style>
  .memo.big { position: static; max-width: 80%; margin: 18px auto 0; font-size: 22px; padding: 12px 16px; display: block; transform: rotate(-2deg); }
  /* detail */
  .detail { min-height: 100dvh; background: linear-gradient(var(--tint, #fdf3e7) 0, var(--bg) 60%); max-width: none; }
  .detail > :global(*) { max-width: 520px; margin-left: auto; margin-right: auto; }
  .ring {
    width: 250px; height: 250px; margin: 18px auto 10px; border-radius: 50%; display: grid; place-items: center;
    border: 3px dashed rgba(255,255,255,.95); outline: 10px solid rgba(255,255,255,.35); outline-offset: -26px;
  }
  .dname { text-align: center; font-size: 38px; font-weight: 400; color: var(--brown); margin: 6px 0 0; line-height: 1.1; }
  .dkcal { text-align: center; color: var(--gray); font-size: 26px; }
  .nutri { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; margin: 26px 18px 0; }
  .nutri :global(div) { display: flex; flex-direction: column; }
  .nutri :global(small) { color: var(--gray); font-size: 12px; }
  .nutri :global(b) { font-size: 26px; font-weight: 400; color: var(--brown); }
  .pill.edit { display: flex; align-items: center; gap: 6px; }
  .acts { display: flex; justify-content: center; gap: 10px; margin-top: 30px; }
  .ai-note { margin: 18px 0 0; text-align: center; color: var(--brown); font-size: 14px; }
  .pill.edit :global(svg) { width: 18px; height: 18px; }
  /* Nutrients: 3 x 2 like nosh */
  .nutri { row-gap: 18px; }
</style>
