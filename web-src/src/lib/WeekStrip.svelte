<!--
  Week strip Mon..Sun around `day`; swipe changes week. `ratio(k)`, if given, is the
  share of the goal eaten that day, drawn as a ring round the date (red when over).
-->
<script lang="ts">
  import { dow } from '../i18n.svelte.ts';
  import { parseDay, addDays, fmtDay } from '../ui.ts';

  interface Props { day: string; today: string; onpick: (day: string) => void; ratio?: (day: string) => number }
  let { day, today, onpick, ratio }: Props = $props();
  const C = 2 * Math.PI * 16;

  const cells = $derived.by(() => {
    const d = parseDay(day);
    const mon = addDays(d, -((d.getDay() + 6) % 7));
    return [...Array(7)].map((_, i) => {
      const x = addDays(mon, i);
      const k = fmtDay(x);
      return { k, x, r: ratio?.(k) || 0 };
    });
  });

  let sx: number | null = null;
  function up(e: PointerEvent) {
    if (sx == null) return;
    const dx = e.clientX - sx;
    sx = null;
    if (Math.abs(dx) < 50) return;
    const k = fmtDay(addDays(parseDay(day), dx > 0 ? -7 : 7));
    onpick(k > today ? today : k);
  }
</script>

<div class="week" role="group" onpointerdown={(e) => (sx = e.clientX)} onpointerup={up}>
  {#each cells as c (c.k)}
    <button class="wd" class:sel={c.k === day} class:today={c.k === today} disabled={c.k > today} onclick={() => onpick(c.k)}>
      <small>{dow()[c.x.getDay()]}</small>
      <b>{c.x.getDate()}{#if c.r}<span class="dring" class:over={c.r > 1}><svg viewBox="0 0 36 36"><circle cx="18" cy="18" r="16" stroke-dasharray="{Math.min(c.r, 1) * C} {C}" /></svg></span>{/if}</b>
    </button>
  {/each}
</div>

<style>
  .wd { display: flex; flex-direction: column; align-items: center; gap: 3px; color: var(--gray); position: relative; }
  .wd :global(small) { font-size: 11px; }
  .wd :global(b) {
    width: 34px; height: 34px; display: grid; place-items: center; border-radius: 50%;
    border: 1.5px solid var(--line); font-weight: 500; color: #8f857d; background: transparent;
  }
  .wd.sel :global(b) { background: #fff; border-color: #fff; color: var(--ink); font-weight: 700; box-shadow: 0 3px 10px rgba(0,0,0,.12); }
  .wd.today::after { content: ''; position: absolute; bottom: -6px; width: 4px; height: 4px; border-radius: 50%; background: #ffb13d; }
  .wd:disabled { opacity: .35; }
  .wd :global(b) { position: relative; }
  .dring { position: absolute; inset: -4px; pointer-events: none; }
  .dring :global(svg) { width: 100%; height: 100%; transform: rotate(-90deg); }
  .dring :global(circle) { fill: none; stroke: #9ed873; stroke-width: 2.6; stroke-linecap: round; animation: ringIn .8s ease-out both; }
  .dring.over :global(circle) { stroke: var(--red); }
</style>
