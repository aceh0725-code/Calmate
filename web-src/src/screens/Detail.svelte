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
  import { tips } from '../tools.ts';
  import { t, lang } from '../i18n.svelte.ts';
  import Sticker from '../lib/Sticker.svelte';
  import type { Meal, NutrientKey } from '../types.ts';

  let { id }: { id: number } = $props();
  const found = $derived(findMeal(id));
  const notes = $derived(found ? tips(found.meal, me().kcal_goal) : []);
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
  async function patch(m: Meal, uid: number, day: string, json: object) {
    try {
      await api(`/meals/${m.id}`, { method: 'PATCH', json });
      await loadDay(uid, day, true);
    } catch {
      sfx('oops');
      toast(t('saveFail'));
    }
  }

  // Portion: every line scaled by the same factor (nosh's 100%).
  let scaling = $state(false);
  const SCALES = [0.5, 0.75, 1.25, 1.5, 2];
  const grams = (m: Meal) => Math.round(m.items.reduce((a, i) => a + (i.grams || 0), 0));
  function scale(m: Meal, uid: number, day: string, f: number) {
    scaling = false;
    const r = (v: number | null) => (v == null ? null : Math.round(v * f * 10) / 10);
    const items = m.items.map((i) => ({ ...i, grams: Math.round(i.grams * f), kcal: Math.round(i.kcal * f), carb: r(i.carb), protein: r(i.protein), fat: r(i.fat), fiber: r(i.fiber), sugar: r(i.sugar), sodium: r(i.sodium) }));
    sfx('stick');
    patch(m, uid, day, { items });
  }

  // The memo note, written in place.
  let memo = $state<string | null>(null);
  function saveMemo(m: Meal, uid: number, day: string) {
    const v = (memo ?? '').trim();
    memo = null;
    if (v !== (m.note || '')) patch(m, uid, day, { note: v });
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
    <div class="dhead">
      <h1 class="pen dname" class:dim={!name}>{name || t('noName')}</h1>
      {#if m.items.length}<button class="pen dpill" onclick={() => (scaling = !scaling)}>{grams(m) ? `${grams(m)}g` : t('portion')}</button>{/if}
    </div>
    {#if scaling}
      <div class="scales">{#each SCALES as f (f)}<button onclick={() => scale(m, uid, day, f)}>×{f}</button>{/each}</div>
    {/if}
    <div class="dkcal pen">{kcalOf(m)} kcal</div>
    <div class="nutri">
      {#each NUTRI as [k, unit] (k)}
        <div><small>{t(k)}</small><b class="pen">{num(m, k, unit)}</b></div>
      {/each}
    </div>
    {#if memo != null}
      <!-- svelte-ignore a11y_autofocus -->
      <textarea class="memo big pen" rows="2" maxlength="120" autofocus bind:value={memo} onblur={() => saveMemo(m, uid, day)}></textarea>
    {:else}
      <button class="memo big pen" class:dim={!m.note} onclick={() => (memo = m.note || '')}>{m.note || t('memoAdd')}</button>
    {/if}
    {#if m.status === 'review' || m.items.some((i) => i.ai_name)}
      <button class="wrong" onclick={() => openLazy(SHEETS.edit, { m, uid, day })}>{t('wrongGuess')}</button>
    {/if}
    {#if m.status === 'review'}<p class="ai-note">{t('aiGuess')}</p>{/if}
    {#if notes.length}
      <section class="tips">
        <h4 class="pen">{t('tips')}</h4>
        {#if m.tip}<p class="pen ai-tip">{m.tip[lang()]}</p>{/if}
        {#each notes.slice(0, m.tip ? 1 : 2) as [k, v] (k)}<p class="pen">{t(k, v)}</p>{/each}
        <small>{t(m.tip ? 'tipsNoteAi' : 'tipsNote')}</small>
      </section>
    {/if}
    <div class="acts">
      {#if m.status === 'review'}<button class="pill" onclick={() => confirm(m, uid, day)}>{t('aiRight')}</button>{/if}
      <button class="pill edit" onclick={() => openLazy(SHEETS.edit, { m, uid, day })}><i>{@html icon.edit}</i>{t('edit')}</button>
    </div>
  </main>
{/if}

<style>
  .memo.big { position: static; max-width: 80%; margin: 18px auto 0; font-size: 22px; padding: 12px 16px; display: block; transform: rotate(-2deg); text-align: left; }
  textarea.memo.big { width: 80%; border: 0; resize: none; font: inherit; font-size: 22px; }
  .dhead { display: flex; justify-content: center; align-items: center; gap: 8px; margin-top: 6px; }
  .dhead .dname { margin: 0; }
  .dpill { padding: 4px 12px; border-radius: 14px; background: rgba(255,255,255,.6); font-size: 22px; color: var(--brown); }
  .scales { display: flex; justify-content: center; gap: 6px; margin-top: 8px; }
  .scales :global(button) { padding: 6px 12px; border-radius: 999px; background: #fff; box-shadow: inset 0 0 0 1.5px var(--line); color: var(--brown); font-size: 13px; font-weight: 600; }
  .wrong { display: block; margin: 16px auto 0; color: #b7ada4; font-size: 13px; text-decoration: underline dotted; }
  .tips { margin: 24px 18px 0; padding: 16px 18px; border-radius: 22px; background: rgba(255,255,255,.7); box-shadow: inset 0 0 0 1.5px #eee5da; }
  .tips h4 { margin: 0 0 6px; font-size: 24px; font-weight: 400; color: var(--brown); border-bottom: 1px solid #eee5da; padding-bottom: 6px; }
  .tips p { margin: 6px 0; font-size: 19px; line-height: 1.45; color: var(--brown); }
  .tips .ai-tip::before { content: '✦ '; color: #ffb13d; }
  .tips small { display: block; margin-top: 8px; color: #c3b9af; font-size: 11px; }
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
