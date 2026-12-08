<!-- Two foods side by side, one serving each; the lighter value is marked. -->
<script lang="ts">
  import { t } from '../i18n.svelte.ts';
  import FoodPick from '../lib/FoodPick.svelte';
  import type { Food, Nutrients } from '../types.ts';

  const NUTRIENTS: [keyof Nutrients, string][] = [['kcal', 'kcal'], ['carb', 'g'], ['protein', 'g'], ['fat', 'g'], ['fiber', 'g'], ['sugar', 'g'], ['sodium', 'mg']];
  const r1 = (v: number | null) => (v == null ? '–' : Math.round(v * 10) / 10);
  let a = $state<Food | null>(null), b = $state<Food | null>(null);
  let na = $state(''), nb = $state('');
  // Less is "better" except protein and fiber.
  const win = (k: keyof Nutrients) => {
    const x = a?.[k], y = b?.[k];
    const more = k === 'protein' || k === 'fiber';
    return x == null || y == null || x === y ? 0 : (x < y) !== more ? 1 : 2;
  };
</script>

<div class="form">
  <h3>{t('cmp.title')}</h3>
  <div class="cmp-in">
    <FoodPick bind:value={na} placeholder={t('cmp.a')} onpick={(f) => (a = f)} />
    <b>VS</b>
    <FoodPick bind:value={nb} placeholder={t('cmp.b')} onpick={(f) => (b = f)} />
  </div>
  <div class="cmp">
    {#if !a || !b}
      <p class="hint">{t('cmp.hint')}</p>
    {:else}
      <div class="cmp-row head"><span></span><b>{a.name}</b><b>{b.name}</b></div>
      <div class="cmp-row"><span>{t('cmp.serving')}</span><i>{a.amount}{a.unit}</i><i>{b.amount}{b.unit}</i></div>
      {#each NUTRIENTS as [k, unit] (k)}
        <div class="cmp-row">
          <span>{k === 'kcal' ? t('cmp.kcal') : t(k)}</span>
          <i class:win={win(k) === 1}>{r1(a[k])}{unit}</i><i class:win={win(k) === 2}>{r1(b[k])}{unit}</i>
        </div>
      {/each}
    {/if}
  </div>
</div>

<style>
  .cmp-in { display: grid; grid-template-columns: 1fr auto 1fr; gap: 6px; align-items: start; }
  .cmp-in > :global(b) { padding-top: 12px; color: var(--gray); }
  .cmp-row { display: grid; grid-template-columns: 70px 1fr 1fr; gap: 6px; padding: 7px 0; border-bottom: 1px dashed var(--line); font-size: 14px; text-align: center; }
  .cmp-row :global(span) { text-align: left; color: var(--gray); font-size: 13px; }
  .cmp-row.head :global(b) { font-size: 13px; color: var(--brown); }
  .cmp-row :global(i) { font-style: normal; }
  .cmp-row i.win { color: #3c7a1d; font-weight: 700; background: var(--green-soft); border-radius: 8px; }
</style>
