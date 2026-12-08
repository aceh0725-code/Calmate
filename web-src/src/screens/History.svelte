<!--
  History: a month calendar with each day's kcal against the goal, this week's
  bars, monthly averages and the weight line. Tapping a day opens it on home.
-->
<script module lang="ts">
  let keep = ''; // month shown, kept while away from the screen
</script>

<script lang="ts">
  import { S, rows, go, me } from '../store.svelte.ts';
  import { api } from '../api.ts';
  import { icon, parseDay, addDays, fmtDay } from '../ui.ts';
  import { t, dow } from '../i18n.svelte.ts';
  import NavBar from '../lib/NavBar.svelte';
  import type { HistoryRow } from '../types.ts';

  let month = $state(keep || S.day.slice(0, 8) + '01'); // first day of the month shown, `YYYY-MM-01`
  $effect(() => { keep = month; });
  const thisMonth = $derived(S.today.slice(0, 8) + '01');
  const first = $derived(parseDay(month));
  const last = $derived(new Date(first.getFullYear(), first.getMonth() + 1, 0));
  const goal = $derived(me().kcal_goal);
  const data = $derived(rows(month, fmtDay(last)));
  const mon = $derived(addDays(parseDay(S.today), -((parseDay(S.today).getDay() + 6) % 7)));
  const week = $derived(rows(fmtDay(mon), fmtDay(addDays(mon, 6))));
  const move = (n: number) => { month = fmtDay(new Date(first.getFullYear(), first.getMonth() + n, 1)); };

  const lead = $derived((first.getDay() + 6) % 7); // Monday first like the week strip
  const cells = $derived([...Array(last.getDate())].map((_, i) => {
    const k = fmtDay(new Date(first.getFullYear(), first.getMonth(), i + 1));
    const r = data?.get(k);
    return { k, d: i + 1, r, kcal: Math.round(r?.kcal || 0) };
  }));

  const logged = $derived(data ? [...data.values()].filter((r) => r.kcal > 0) : []);
  const avg = $derived(logged.length ? Math.round(logged.reduce((a, r) => a + r.kcal, 0) / logged.length) : 0);
  const over = $derived(logged.filter((r) => r.kcal > goal).length);

  /** Seven bars, Monday to Sunday, with the goal as a dashed line. */
  const W = 300, H = 120, bw = 22, gap = W / 7;
  const vals = $derived([...Array(7)].map((_, i) => Math.round(week?.get(fmtDay(addDays(mon, i)))?.kcal || 0)));
  const top = $derived(Math.max(goal * 1.25, ...vals));
  const y = (v: number) => H - (v / top) * H;

  /** CalJimi-style: first ever, now, target, and change so far. */
  let wr = $state<{ first: number | null; last: number | null }>({ first: null, last: null });
  api<typeof wr>('/weights').then((r) => (wr = r)).catch(() => {});
  const wFirst = $derived(wr.first), wNow = $derived(wr.last);
  type Weighed = HistoryRow & { weight: number };
  const weighed = (r: HistoryRow): r is Weighed => !!r.weight;
  const wGoal = $derived(me().weight_goal);
  const r10 = (v: number) => Math.round(v * 10) / 10;

  /** The month's weights as a line with the first and last values. */
  const pts = $derived(data ? [...data.values()].filter(weighed) : []);
  const LW = 300, LH = 90;
  const line = $derived.by(() => {
    if (!pts.length) return null;
    const w = pts.map((r) => r.weight);
    const lo = Math.min(...w) - 0.5, hi = Math.max(...w) + 0.5;
    const x = (r: HistoryRow) => 10 + ((+r.day.slice(8) - 1) / 30) * (LW - 20);
    const yy = (v: number) => 8 + (1 - (v - lo) / (hi - lo)) * (LH - 16);
    const a = pts[0], b = pts[pts.length - 1];
    return { dots: pts.map((r) => [x(r), yy(r.weight)]), b, diff: r10(b.weight - a.weight) };
  });
</script>

{#snippet stat(label: string, v: string | number, unit: string)}<div><small>{label}</small><b class="pen">{v}</b><span>{unit}</span></div>{/snippet}

<main class="history">
  <header class="top">
    <button class="ibtn" aria-label={t('back')} onclick={() => go('#/')}>{@html icon.back}</button>
    <span class="top-title">{t('hist.title')}</span>
    <a class="chip-btn" href="#/report">{t('rep.title')}</a>
  </header>
  <section class="book cal">
    <div class="cal-head">
      <button class="ibtn" aria-label="&lt;" onclick={() => move(-1)}>{@html icon.back}</button>
      <b class="pen">{t('hist.month', { y: first.getFullYear(), m: first.getMonth() + 1 })}</b>
      <button class="ibtn" aria-label="&gt;" disabled={month >= thisMonth} onclick={() => move(1)}>{@html icon.chevron}</button>
    </div>
    <div class="cal-grid">
      {#each [1, 2, 3, 4, 5, 6, 0] as i (i)}<small>{dow()[i]}</small>{/each}
      {#each Array(lead) as _}<i></i>{/each}
      {#each cells as c (c.k)}
        <button class="cd" class:today={c.k === S.today} class:over={c.kcal > goal} class:ok={c.kcal && c.kcal <= goal}
          disabled={c.k > S.today} onclick={() => { S.day = c.k; go('#/'); }}>
          <b>{c.d}</b><small>{c.kcal || (c.r?.meals ? '·' : '')}</small>
        </button>
      {/each}
    </div>
    <div class="stats">
      {@render stat(t('hist.avg'), avg ? `${avg}` : '–', 'kcal')}
      {@render stat(t('hist.days'), logged.length, t('hist.dayUnit'))}
      {@render stat(t('hist.over'), over, t('hist.dayUnit'))}
    </div>
  </section>
  <section class="book">
    <div class="book-label">{t('hist.week')}</div>
    <div>
      <svg viewBox="0 -14 {W} {H + 32}" class="chart">
        {#each vals as v, i (i)}
          {@const x = i * gap + (gap - bw) / 2}
          <rect x={x} y={y(v)} width={bw} height={H - y(v)} rx="7" class={v > goal ? 'over' : 'ok'} />
          {#if v}<text x={x + bw / 2} y={y(v) - 4} class="v">{v}</text>{/if}
          <text x={x + bw / 2} y={H + 14} class="d">{dow()[(i + 1) % 7]}</text>
        {/each}
        <line x1="0" x2={W} y1={y(goal)} y2={y(goal)} class="goal" />
      </svg>
    </div>
  </section>
  <section class="book">
    <div class="book-label">{t('hist.weight')}</div>
    {#if wNow != null || wGoal}
      {@const d = wFirst != null && wNow != null ? r10(wNow - wFirst) : null}
      {@const left = wGoal && wNow ? r10(wNow - wGoal) : null}
      <div class="stats w5">
        {#each [[t('w.start'), wFirst], [t('w.now'), wNow], [t('w.goal'), wGoal], [t('w.change'), d == null ? null : `${d > 0 ? '+' : ''}${d}`], [t('w.left'), left]] as [l, v] (l)}
          <div><small>{l}</small><b class="pen">{v ?? '–'}</b><span>{v == null ? '' : 'kg'}</span></div>
        {/each}
      </div>
    {/if}
    {#if line}
      <div>
        <div><svg viewBox="0 0 {LW} {LH}" class="chart"><polyline points={line.dots.map((p) => p.join(',')).join(' ')} class="wline" />
          {#each line.dots as [cx, cy]}<circle {cx} {cy} r="3.5" class="wdot" />{/each}</svg></div>
        <div class="wsum"><span class="pen">{line.b.weight}kg</span>{#if pts.length > 1}<small>{line.diff > 0 ? '+' : ''}{line.diff}kg</small>{/if}</div>
      </div>
    {:else}
      <p class="hint">{t('hist.noWeight')}</p>
    {/if}
  </section>
  <NavBar active="history" />
</main>

<style>
  .cal-grid { display: grid; grid-template-columns: repeat(7, 1fr); gap: 4px 2px; text-align: center; }
  .cal-grid > :global(small) { font-size: 11px; color: var(--gray); }
  .cd { display: flex; flex-direction: column; align-items: center; padding: 4px 0; border-radius: 12px; min-height: 46px; }
  .cd :global(b) { font-size: 14px; font-weight: 500; width: 26px; height: 26px; line-height: 26px; border-radius: 50%; }
  .cd :global(small) { font-size: 10px; color: var(--gray); min-height: 13px; }
  .cd.ok :global(b) { background: var(--green-soft); color: #3f8a1e; }
  .cd.over :global(b) { background: #ffe1dc; color: var(--red); }
  .cd.today :global(b) { box-shadow: 0 0 0 2px #ffb13d inset; }
  .cd:disabled { opacity: .35; }
  .chart { width: 100%; height: auto; display: block; margin-top: 8px; }
  .chart rect.ok { fill: #bfe6a3; }
  .chart rect.over { fill: #ffb3a8; }
  .chart .goal { stroke: #ffb13d; stroke-width: 1.5; stroke-dasharray: 4 4; }
  .chart :global(text) { font-size: 10px; text-anchor: middle; fill: var(--gray); }
  .chart text.v { fill: var(--brown); }
  .chart .wline { fill: none; stroke: #5aaee0; stroke-width: 2.5; stroke-linejoin: round; stroke-linecap: round; }
  .chart .wdot { fill: #fff; stroke: #5aaee0; stroke-width: 2; }
  .wsum { display: flex; align-items: baseline; gap: 8px; }
  .wsum :global(span) { font-size: 26px; color: var(--brown); }
  .wsum :global(small) { color: var(--gray); }
  .stats.w5 { grid-template-columns: repeat(5, 1fr); border-top: 0; margin-top: 4px; padding-top: 0; }
  .stats.w5 :global(b) { font-size: 20px; }
</style>
