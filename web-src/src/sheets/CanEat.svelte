<!-- Search a food and see at once whether it fits in what is left today. -->
<script>
  import { S, dayData } from '../store.svelte.js';
  import { t } from '../i18n.svelte.js';
  import { budget } from '../tools.js';
  import FoodPick from '../lib/FoodPick.svelte';

  const left = $derived(budget(dayData(S.me.id, S.day)).left);
  let food = $state(null);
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
      {#if food.sodium * k > 1000}<p class="warn">{t('can.salty', { mg: Math.round(food.sodium * k) })}</p>{/if}
      {#if after < 0 && kcal / 2 <= left}<p class="hint">{t('can.half')}</p>{/if}
    {/if}
  </div>
</div>
