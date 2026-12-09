<!-- Month calendar with each day's kcal; tapping a day jumps home to it. -->
<script lang="ts">
  import { S, rows, me } from '../store.svelte.ts';
  import { icon, parseDay, fmtDay } from '../ui.ts';
  import { t, dow } from '../i18n.svelte.ts';
  import type { SheetProps } from '../sheet.svelte.ts';

  let { close }: SheetProps<string> = $props();
  let month = $state(S.day.slice(0, 8) + '01'); // first day of the month shown
  const thisMonth = $derived(S.today.slice(0, 8) + '01');
  const first = $derived(parseDay(month));
  const last = $derived(new Date(first.getFullYear(), first.getMonth() + 1, 0));
  const goal = $derived(me().kcal_goal);
  const data = $derived(rows(month, fmtDay(last)));
  const move = (n: number) => { month = fmtDay(new Date(first.getFullYear(), first.getMonth() + n, 1)); };
  const lead = $derived((first.getDay() + 6) % 7); // Monday first like the week strip
  const cells = $derived([...Array(last.getDate())].map((_, i) => {
    const k = fmtDay(new Date(first.getFullYear(), first.getMonth(), i + 1));
    const r = data?.get(k);
    return { k, d: i + 1, r, kcal: Math.round(r?.kcal || 0) };
  }));
</script>

<div class="cal-head">
  <button class="ibtn" aria-label="&lt;" onclick={() => move(-1)}>{@html icon.back}</button>
  <b class="pen">{t('hist.month', { y: first.getFullYear(), m: first.getMonth() + 1 })}</b>
  <button class="ibtn" aria-label="&gt;" disabled={month >= thisMonth} onclick={() => move(1)}>{@html icon.chevron}</button>
</div>
{#key month}
  <div class="cal-grid">
    {#each [1, 2, 3, 4, 5, 6, 0] as i (i)}<small>{dow()[i]}</small>{/each}
    {#each Array(lead) as _}<i></i>{/each}
    {#each cells as c (c.k)}
      <button class="cd" class:sel={c.k === S.day} class:today={c.k === S.today} class:over={c.kcal > goal} class:ok={c.kcal && c.kcal <= goal}
        style="animation-delay:{c.d * 8}ms" disabled={c.k > S.today} onclick={() => close(c.k)}>
        <b>{c.d}</b><small>{c.kcal || (c.r?.meals ? '·' : '')}</small>
      </button>
    {/each}
    {#each Array(42 - lead - cells.length) as _}<i></i>{/each}
  </div>
{/key}
<button class="pill jump" class:gone={S.day === S.today} disabled={S.day === S.today} tabindex={S.day === S.today ? -1 : 0} onclick={() => close(S.today)}>{t('cal.today')}</button>

<style>
  .cal-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 4px; }
  .cal-head :global(b) { font-size: 20px; color: var(--brown); }
  .cal-grid { display: grid; grid-template-columns: repeat(7, 1fr); grid-template-rows: 18px repeat(6, 46px); gap: 4px 2px; text-align: center; } /* always six week rows: the sheet keeps one height */
  .cal-grid > :global(small) { font-size: 11px; color: var(--gray); }
  .cd { display: flex; flex-direction: column; align-items: center; padding: 4px 0; border-radius: 12px; min-height: 46px; animation: pop .3s cubic-bezier(.3,1.4,.5,1) both; }
  .cd :global(b) { font-size: 14px; font-weight: 500; width: 26px; height: 26px; line-height: 26px; border-radius: 50%; }
  .cd :global(small) { font-size: 10px; color: var(--gray); min-height: 13px; }
  .cd.ok :global(b) { background: var(--green-soft); color: #3f8a1e; }
  .cd.over :global(b) { background: #ffe1dc; color: var(--red); }
  .cd.today :global(b) { box-shadow: 0 0 0 2px #ffb13d inset; }
  .cd.sel { background: #fff; box-shadow: var(--shadow); }
  .cd:disabled { opacity: .35; }
  .jump { display: block; margin: 14px auto 0; }
  .jump.gone { visibility: hidden; } /* keeps its space so the sheet height never changes */
</style>
