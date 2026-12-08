<!--
  Weekly report (nosh has one, CalJimi a daily one): the week's numbers, the
  carb/protein/fat split as a donut, and a few plain rule-based tips.
-->
<script module lang="ts">
  let keep = ''; // Monday shown, kept while away from the screen
</script>

<script lang="ts">
  import { S, rows, go, me } from '../store.svelte.ts';
  import { icon, parseDay, addDays, fmtDay } from '../ui.ts';
  import { t } from '../i18n.svelte.ts';
  import type { HistoryRow } from '../types.ts';

  const monOf = (k: string) => { const d = parseDay(k); return fmtDay(addDays(d, -((d.getDay() + 6) % 7))); };
  let week = $state(keep || monOf(S.day));
  $effect(() => { keep = week; });
  const thisWeek = $derived(monOf(S.today));
  const sun = $derived(fmtDay(addDays(parseDay(week), 6)));
  const data = $derived(rows(week, sun));
  const move = (n: number) => { week = fmtDay(addDays(parseDay(week), 7 * n)); };
  const goal = $derived(me().kcal_goal);

  const r = $derived.by(() => {
    const days = data ? [...data.values()] : [];
    const logged = days.filter((r) => r.kcal > 0);
    const n = logged.length || 1;
    type Num = Exclude<keyof HistoryRow, 'day'>;
    const sum = (k: Num, list = logged) => list.reduce((a, r) => a + (r[k] || 0), 0);
    const avg = Math.round(sum('kcal') / n);
    const over = logged.filter((r) => r.kcal > goal).length;
    const burned = Math.round(sum('burned', days));
    const water = Math.round(sum('water_ml', days) / 7);
    const ws = days.map((r) => r.weight).filter((w): w is number => !!w);
    const wDiff = ws.length > 1 ? Math.round((ws[ws.length - 1] - ws[0]) * 10) / 10 : null;
    // Share of energy from each macro (4 / 4 / 9 kcal per gram).
    const e = { carb: sum('carb') * 4, protein: sum('protein') * 4, fat: sum('fat') * 9 };
    const eAll = e.carb + e.protein + e.fat || 1;
    type Macro = keyof typeof e;
    const MACROS: Macro[] = ['carb', 'protein', 'fat'];
    const pct = (k: Macro) => Math.round((e[k] / eAll) * 100);
    const sodium = Math.round(sum('sodium') / n), sugar = Math.round(sum('sugar') / n), fiber = Math.round(sum('fiber') / n);

    const tips: string[] = [];
    if (logged.length < 4) tips.push(t('tip.log'));
    if (logged.length && avg > goal) tips.push(t('tip.over', { n: avg - goal }));
    if (logged.length >= 3 && avg < goal * 0.7) tips.push(t('tip.under'));
    if (eAll > 1 && pct('protein') < 15) tips.push(t('tip.protein', { p: pct('protein') }));
    if (eAll > 1 && pct('fat') > 35) tips.push(t('tip.fat', { p: pct('fat') }));
    if (sodium > 2000) tips.push(t('tip.sodium', { mg: sodium }));
    if (sugar > 50) tips.push(t('tip.sugar', { g: sugar }));
    if (logged.length && fiber > 0 && fiber < 15) tips.push(t('tip.fiber', { g: fiber }));
    tips.push(burned ? t('tip.moved', { kcal: burned }) : t('tip.move'));
    if (tips.length === 1 && logged.length >= 4) tips.unshift(t('tip.good'));

    const C = 2 * Math.PI * 40;
    let at = 0;
    const arcs = MACROS.map((k) => {
      const len = (e[k] / eAll) * C;
      const a = { k, len, off: -at, C };
      at += len;
      return a;
    });
    return { logged: logged.length, avg, over, burned, water, wDiff, eAll, pct, sodium, sugar, fiber, tips, arcs };
  });
  const m = $derived(parseDay(week)), s2 = $derived(parseDay(sun));
</script>

{#snippet stat(label: string, v: string | number, unit: string)}<div><small>{label}</small><b class="pen">{v}</b><span>{unit}</span></div>{/snippet}

<main class="history report">
  <header class="top">
    <button class="ibtn" aria-label={t('back')} onclick={() => go('#/history')}>{@html icon.back}</button>
    <span class="top-title">{t('rep.title')}</span>
    <span class="ibtn"></span>
  </header>
  <section class="book">
    <div class="cal-head">
      <button class="ibtn" aria-label="&lt;" onclick={() => move(-1)}>{@html icon.back}</button>
      <b class="pen">{m.getMonth() + 1}.{m.getDate()} – {s2.getMonth() + 1}.{s2.getDate()}</b>
      <button class="ibtn" aria-label="&gt;" disabled={week >= thisWeek} onclick={() => move(1)}>{@html icon.chevron}</button>
    </div>
    <div class="stats">
      {@render stat(t('hist.avg'), r.logged ? r.avg : '–', 'kcal')}
      {@render stat(t('hist.days'), r.logged, t('hist.dayUnit'))}
      {@render stat(t('hist.over'), r.over, t('hist.dayUnit'))}
    </div>
    <div class="stats">
      {@render stat(t('rep.burned'), r.burned, 'kcal')}
      {@render stat(t('rep.water'), r.water, 'ml')}
      {@render stat(t('rep.weight'), r.wDiff == null ? '–' : `${r.wDiff > 0 ? '+' : ''}${r.wDiff}`, 'kg')}
    </div>
  </section>
  <section class="book">
    <div class="book-label">{t('rep.macro')}</div>
    <div class="donut-row">
      <div class="donut">
        <svg viewBox="0 0 100 100">
          {#if r.eAll > 1}
            {#each r.arcs as a (a.k)}<circle cx="50" cy="50" r="40" class="d-{a.k}" stroke-dasharray="{a.len} {a.C}" stroke-dashoffset={a.off} />{/each}
          {:else}
            <circle cx="50" cy="50" r="40" class="d-none" />
          {/if}
        </svg>
      </div>
      <div class="legend">
        {#each r.arcs as { k } (k)}
          <div><i class="d-{k}"></i>{t(k)}<b>{r.eAll > 1 ? r.pct(k) : 0}%</b></div>
        {/each}
        <small>{t('rep.per', { na: r.sodium, sugar: r.sugar, fiber: r.fiber })}</small>
      </div>
    </div>
  </section>
  <section class="book">
    <div class="book-label">{t('rep.tips')}</div>
    <ul class="tips">{#each r.tips as x}<li>{x}</li>{/each}</ul>
    <p class="hint small">{t('rep.note')}</p>
  </section>
</main>

<style>
  /* Weekly report */
  .donut-row { display: flex; align-items: center; gap: 18px; margin-top: 8px; }
  .donut :global(svg) { width: 120px; height: 120px; transform: rotate(-90deg); }
  .donut :global(circle) { fill: none; stroke-width: 16; animation: ringIn 1s ease-out both; }
  .d-carb { stroke: #ffc56b; background: #ffc56b; }
   .d-protein { stroke: #7cc6f0; background: #7cc6f0; }
   .d-fat { stroke: #f39a8a; background: #f39a8a; }
  .d-none { stroke: #efe9e2; }
  .legend { display: flex; flex-direction: column; gap: 6px; font-size: 14px; }
  .legend :global(div) { display: flex; align-items: center; gap: 6px; }
  .legend :global(i) { width: 10px; height: 10px; border-radius: 3px; }
  .legend :global(b) { margin-left: auto; padding-left: 10px; color: var(--brown); }
  .legend :global(small) { color: var(--gray); font-size: 11px; margin-top: 4px; }
  .tips { margin: 8px 0 0; padding-left: 18px; display: flex; flex-direction: column; gap: 8px; color: var(--brown); }
  .hint.small { font-size: 11px; margin-top: 10px; }
</style>
