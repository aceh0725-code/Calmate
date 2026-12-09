<!--
  History: a month calendar with each day's kcal against the goal, this week's
  bars, monthly averages and the weight line. Tapping a day opens it on home.
-->
<script module lang="ts">
  let keep = ''; // month shown, kept while away from the screen
</script>

<script lang="ts">
  import { S, rows, go, me, loadDay, dayData } from '../store.svelte.ts';
  import { api } from '../api.ts';
  import { icon, parseDay, addDays, fmtDay, MEAL_KINDS, mealLabel, kcalOf } from '../ui.ts';
  import { t, dow } from '../i18n.svelte.ts';
  import NavBar from '../lib/NavBar.svelte';
  import Sticker from '../lib/Sticker.svelte';
  import type { Day, HistoryRow } from '../types.ts';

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

  // This week in detail: the day endpoint has each day's meals and exercises.
  const weekDays = $derived([...Array(7)].map((_, i) => fmtDay(addDays(mon, i))).filter((k) => k <= S.today));
  $effect(() => { for (const k of weekDays) loadDay(me().id, k); });
  const wk = $derived(weekDays.map((k) => dayData(me().id, k)).filter((d): d is Day => !!d));
  const wMeals = $derived(wk.flatMap((d) => d.meals));
  const byKind = $derived(MEAL_KINDS.map((k) => {
    const ms = wMeals.filter((m) => m.meal_type === k);
    return { k, n: ms.length, kcal: ms.reduce((a, m) => a + kcalOf(m), 0) };
  }));
  const kindMax = $derived(Math.max(1, ...byKind.map((b) => b.kcal)));
  const exs = $derived(wk.flatMap((d) => d.exercises));
  const ex = $derived.by(() => {
    const mins = new Map<string, number>();
    for (const x of exs) mins.set(x.kind, (mins.get(x.kind) || 0) + x.minutes);
    const top = [...mins].sort((a, b) => b[1] - a[1])[0]?.[0];
    return { min: exs.reduce((a, x) => a + x.minutes, 0), kcal: Math.round(exs.reduce((a, x) => a + x.kcal, 0)), days: wk.filter((d) => d.exercises.length).length, top };
  });

  // Streak and badges from the last 120 days. Today not logged yet doesn't break it.
  const long = $derived(rows(fmtDay(addDays(parseDay(S.today), -119)), S.today));
  const has = (k: string) => (long?.get(k)?.meals || 0) > 0;
  const streak = $derived.by(() => {
    let d = parseDay(S.today), n = 0;
    if (!has(S.today)) d = addDays(d, -1);
    while (has(fmtDay(d))) { n++; d = addDays(d, -1); }
    return n;
  });
  const best = $derived.by(() => {
    let run = 0, top = 0;
    for (let i = 119; i >= 0; i--) { run = has(fmtDay(addDays(parseDay(S.today), -i))) ? run + 1 : 0; top = Math.max(top, run); }
    return top;
  });
  const all = $derived(long ? [...long.values()] : []);
  const count = (f: (r: HistoryRow) => boolean) => all.filter(f).length;
  // Each badge: i18n key, earned, colour, a small hand-drawn glyph (24 x 24).
  const GLYPH = {
    leaf: '<path d="M6 18c0-8 5-12 12-12 0 8-4 12-12 12zM6 18l7-7"/>',
    flame: '<path d="M12 3c1 4 5 6 5 11a5 5 0 0 1-10 0c0-3 2-4 2-7 2 1 3 3 3 5 1-2 1-5 0-9z"/>',
    star: '<path d="M12 4l2.4 5 5.4.6-4 3.7 1.1 5.4L12 16l-4.9 2.7 1.1-5.4-4-3.7 5.4-.6z"/>',
    drop: '<path d="M12 4c3 4 6 7 6 10a6 6 0 0 1-12 0c0-3 3-6 6-10z"/>',
    run: '<circle cx="14" cy="5" r="2"/><path d="M8 21l3-6 3 3v4M7 11l4-3 3 3 3 1M11 8l-1 5"/>',
    scale: '<rect x="4" y="5" width="16" height="14" rx="4"/><path d="M9 10a3 3 0 0 1 6 0M12 10l1-2"/>',
  };
  const badges = $derived([
    ['bd.first', all.some((r) => r.meals > 0), '#ffb13d', GLYPH.leaf],
    ['bd.s3', best >= 3, '#ff8a65', GLYPH.flame],
    ['bd.s7', best >= 7, '#ff6f61', GLYPH.flame],
    ['bd.s30', best >= 30, '#e0484a', GLYPH.flame],
    ['bd.goal7', count((r) => r.kcal > 0 && r.kcal <= goal) >= 7, '#7cc95a', GLYPH.star],
    ['bd.water', count((r) => r.water_ml >= 2000) >= 5, '#5aaee0', GLYPH.drop],
    ['bd.move', count((r) => r.burned > 0) >= 5, '#a084dc', GLYPH.run],
    ['bd.weigh', count((r) => r.weight != null) >= 10, '#8d7b6a', GLYPH.scale],
  ] as const);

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
    <span class="top-title">{t('tab.stats')}</span>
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
    <div class="book-label">{t('st.meals')}</div>
    <div class="kinds">
      {#each byKind as b (b.k)}
        <span>{mealLabel(b.k)}</span><i><s style="width:{(b.kcal / kindMax) * 100}%"></s></i><b>{b.kcal} kcal</b><small>{t('st.times', { n: b.n })}</small>
      {/each}
    </div>
  </section>
  <section class="book">
    <div class="book-label">{t('st.ex')}</div>
    {#if exs.length}
      <div class="stats">
        {@render stat(t('st.exMin'), ex.min, t('min'))}
        {@render stat(t('st.exKcal'), ex.kcal, 'kcal')}
        {@render stat(t('st.exDays'), ex.days, t('hist.dayUnit'))}
      </div>
      {#if ex.top}<p class="hint">{t('st.exTop', { kind: t('ex.' + ex.top) })}</p>{/if}
    {:else}
      <p class="hint">{t('st.exNone')}</p>
    {/if}
  </section>
  {#if wMeals.length}
    <section class="book">
      <div class="book-label">{t('st.photos')}</div>
      <div class="gallery">
        {#each wMeals as m (m.id)}<a href="#/meal/{m.id}"><Sticker meal={m} /></a>{/each}
      </div>
    </section>
  {/if}
  <section class="book">
    <div class="streak">
      <div><b class="pen">{streak}</b><span>{t('st.streak')}</span></div>
      <small>{t('st.best', { n: best })}</small>
    </div>
    <div class="badges">
      {#each badges as [k, got, color, glyph] (k)}
        <div class:got><i style="--c:{color}"><svg viewBox="0 0 24 24">{@html glyph}</svg></i><small>{t(k)}</small></div>
      {/each}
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
  .kinds { display: grid; grid-template-columns: auto 1fr auto auto; align-items: center; gap: 8px 10px; margin-top: 10px; font-size: 13px; }
  .kinds :global(i) { height: 8px; border-radius: 4px; background: #efe9e2; overflow: hidden; }
  .kinds :global(s) { display: block; height: 100%; border-radius: 4px; background: #ffc56b; }
  .kinds :global(b) { font-weight: 600; color: var(--brown); text-align: right; }
  .kinds :global(small) { color: var(--gray); font-size: 11px; }
  .gallery { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; margin-top: 8px; }
  .gallery :global(a) { aspect-ratio: 1; display: grid; place-items: center; min-width: 0; overflow: hidden; }
  .gallery :global(img.st) { width: auto; height: auto; max-width: 100%; max-height: 100%; }
  .gallery :global(.ph) { width: 85%; height: 85%; }
  .gallery :global(.ph img) { width: 100%; height: 100%; object-fit: cover; }
  .streak { display: flex; justify-content: space-between; align-items: baseline; }
  .streak :global(b) { font-size: 40px; font-weight: 400; color: #ff6f61; margin-right: 6px; }
  .streak :global(span) { color: var(--brown); font-size: 15px; }
  .streak :global(small) { color: var(--gray); }
  .badges { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px 4px; margin-top: 12px; text-align: center; }
  .badges :global(i) { display: grid; place-items: center; width: 52px; height: 52px; margin: 0 auto 4px; border-radius: 50%; border: 2.5px dashed #d8cfc5; color: #cfc6bc; transform: rotate(-6deg); }
  .badges :global(svg) { width: 26px; height: 26px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .badges :global(.got i) { border: 2.5px solid var(--c); background: color-mix(in srgb, var(--c) 16%, #fff); color: var(--c); }
  .badges :global(small) { font-size: 11px; color: var(--gray); }
  .badges :global(.got small) { color: var(--brown); font-weight: 600; }
  .stats.w5 { grid-template-columns: repeat(5, 1fr); border-top: 0; margin-top: 4px; padding-top: 0; }
  .stats.w5 :global(b) { font-size: 20px; }
</style>
