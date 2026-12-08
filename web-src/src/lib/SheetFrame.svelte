<!-- A bottom sheet: slides up on mount, down when `out`; a tap outside closes it. -->
<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  let { out, onclose, children }: { out: boolean; onclose: () => void; children: Snippet } = $props();
  let on = $state(false);
  onMount(() => { requestAnimationFrame(() => (on = true)); });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="sheet-wrap" class:on={on && !out} onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="sheet"><div class="grab"></div>{@render children()}</div>
</div>

<style>
  .sheet-wrap { position: fixed; inset: 0; background: rgba(40,30,20,0); transition: background .2s; z-index: 10; display: flex; align-items: flex-end; justify-content: center; }
  .sheet-wrap.on { background: rgba(40,30,20,.35); }
  .sheet-wrap.on .sheet { transform: none; }
  .grab { width: 40px; height: 5px; border-radius: 3px; background: var(--line); margin: 0 auto 10px; }
</style>
