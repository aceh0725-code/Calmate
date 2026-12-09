<!--
  Week strip Mon..Sun around `day`. Weeks scroll sideways under the finger and snap;
  settling on another week picks the same weekday there (never past today).
  `ratio(k)`, if given, is the share of the goal eaten that day, drawn as a ring
  round the date (red when over).
-->
<script lang="ts">
  import { dow } from '../i18n.svelte.ts';
  import { parseDay, addDays, fmtDay } from '../ui.ts';

  interface Props { day: string; today: string; onpick: (day: string) => void; ratio?: (day: string) => number }
  let { day, today, onpick, ratio }: Props = $props();
  const C = 2 * Math.PI * 16;
  const WEEKS = 52; // a year back; older days come from the history calendar

  const monOf = (d: Date) => addDays(d, -((d.getDay() + 6) % 7));
  const weeks = $derived.by(() => {
    const last = monOf(parseDay(today));
    const first = new Date(Math.min(+monOf(parseDay(day)), +addDays(last, -7 * WEEKS)));
    const n = Math.round((+last - +first) / 864e5 / 7) + 1; // round: DST days aren't 24 h
    return [...Array(n)].map((_, w) => [...Array(7)].map((_, i) => {
      const x = addDays(first, w * 7 + i);
      const k = fmtDay(x);
      return { k, x, r: ratio?.(k) || 0 };
    }));
  });
  const sel = $derived(weeks.findIndex((w) => w[0].k <= day && day <= w[6].k));

  let el = $state<HTMLDivElement>();
  const page = () => (el ? Math.round(el.scrollLeft / (el.clientWidth || 1)) : sel);

  // The selected week in view: on mount, and when the day changes elsewhere.
  $effect(() => {
    const i = sel;
    if (el && page() !== i) el.scrollLeft = i * el.clientWidth;
  });

  function settle() {
    const i = page();
    if (i === sel || !weeks[i]) return;
    const k = weeks[i][(parseDay(day).getDay() + 6) % 7].k;
    onpick(k > today ? today : k);
  }

  // After the scroll comes to rest (no `scrollend` before Safari 18.2: wait for quiet).
  $effect(() => {
    if (!el) return;
    const node = el;
    if ('onscrollend' in window) {
      node.addEventListener('scrollend', settle);
      return () => node.removeEventListener('scrollend', settle);
    }
    let timer: ReturnType<typeof setTimeout> | undefined;
    const quiet = () => { clearTimeout(timer); timer = setTimeout(settle, 150); };
    node.addEventListener('scroll', quiet, { passive: true });
    return () => { clearTimeout(timer); node.removeEventListener('scroll', quiet); };
  });
</script>

<div class="week" role="group" bind:this={el}>
  {#each weeks as w (w[0].k)}
    <div class="wk">
      {#each w as c (c.k)}
        <button class="wd" class:sel={c.k === day} class:today={c.k === today} disabled={c.k > today} onclick={() => onpick(c.k)}>
          <small>{dow()[c.x.getDay()]}</small>
          <b>{c.x.getDate()}{#if c.r}<span class="dring" class:over={c.r > 1}><svg viewBox="0 0 36 36"><circle cx="18" cy="18" r="16" stroke-dasharray="{Math.min(c.r, 1) * C} {C}" /></svg></span>{/if}</b>
        </button>
      {/each}
    </div>
  {/each}
</div>

<style>
  .wk { flex: 0 0 100%; display: grid; grid-template-columns: repeat(7, 1fr); gap: 4px; padding: 5px 0 9px; scroll-snap-align: start; scroll-snap-stop: always; }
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
