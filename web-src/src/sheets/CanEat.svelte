<!-- Search a food and see at once whether it fits in what is left today. -->
<script lang="ts">
  import { S, dayData, me } from '../store.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { budget } from '../tools.ts';
  import FoodPick from '../lib/FoodPick.svelte';
  import type { Food } from '../types.ts';

  const left = $derived(budget(dayData(me().id, S.day)).left);
  let food = $state<Food | null>(null);
  let k = $state(1);
  let name = $state('');
  const kcal = $derived(food ? Math.round(food.kcal * k) : 0);
  const after = $derived(left - kcal);
</script>

<div class="form">
  <h3>{t('can.title')}</h3>
  <FoodPick bind:value={name} placeholder={t('can.placeholder')} onpick={(f) => { food = f; k = 1; }} />
  <div class="verdict-box">
    {#if !food}
      <p class="hint">{t('can.hint', { left })}</p>
    {:else}
      <div class="verdict {after >= 0 ? 'ok' : 'no'}">
        <b class="pen">{t(after >= 0 ? 'can.yes' : 'can.no')}</b>
        <span>{after >= 0 ? t('can.after', { n: after }) : t('can.over', { n: -after })}</span>
      </div>
      <div class="chips">
        {#each [0.5, 1, 1.5, 2] as x (x)}
          <button type="button" class:on={x === k} onclick={() => (k = x)}>×{x}</button>
        {/each}
      </div>
      <p class="hint">{food.name} {Math.round(food.amount * k)}{food.unit} · {kcal} kcal</p>
      {#if (food.sodium ?? 0) * k > 1000}<p class="warn">{t('can.salty', { mg: Math.round((food.sodium ?? 0) * k) })}</p>{/if}
      {#if after < 0 && kcal / 2 <= left}<p class="hint">{t('can.half')}</p>{/if}
    {/if}
  </div>
</div>

<style>
  .verdict { display: flex; flex-direction: column; align-items: center; padding: 14px; border-radius: 18px; animation: pop .35s cubic-bezier(.2,1.4,.5,1); }
  .verdict :global(b) { font-size: 30px; font-weight: 400; }
  .verdict.ok { background: var(--green-soft); color: #3c7a1d; }
  .verdict.no { background: #ffe1dc; color: var(--red); }
  .verdict-box { display: flex; flex-direction: column; gap: 10px; }
  .warn { margin: 0; font-size: 13px; color: #c46a1e; }
</style>
