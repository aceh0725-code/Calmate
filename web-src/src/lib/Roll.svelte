<!--
  A number whose digits roll like an odometer from the value last shown under
  `key` (nosh-style: adding or deleting a meal, or changing day).
-->
<script module lang="ts">
  const rolled = new Map<string, string>();
</script>

<script lang="ts">
  let { key, value }: { key: string; value: number | string } = $props();
  const s = $derived(String(value));
  let shown = $state('');

  $effect(() => {
    const to = s;
    const old = String(rolled.get(key) ?? to).padStart(to.length, ' ').slice(-to.length);
    rolled.set(key, to);
    shown = old;
    if (old === to) return;
    let b = 0;
    const a = requestAnimationFrame(() => (b = requestAnimationFrame(() => (shown = to))));
    return () => { cancelAnimationFrame(a); cancelAnimationFrame(b); };
  });

  const at = (d: string | undefined) => `translateY(${-(d === ' ' || d === undefined ? 10 : +d) * (100 / 11)}%)`;
</script>

<span class="roll" aria-label={s}>
  {#each [...s] as _, i (i)}
    <span class="dg"><span class="strip" style:transform={at(shown.padStart(s.length, ' ')[i])}>{#each '0123456789 ' as d}<i>{d}</i>{/each}</span></span>
  {/each}
</span>

<style>
  .roll { display: inline-flex; }
  .dg { display: inline-block; height: 1.1em; overflow: hidden; }
  .strip { display: flex; flex-direction: column; transition: transform .7s cubic-bezier(.3,1.25,.5,1); }
  .strip :global(i) { font-style: normal; height: 1.1em; line-height: 1.1em; text-align: center; }
</style>
