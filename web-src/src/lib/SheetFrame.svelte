<!-- A bottom sheet: slides up on mount, down when `out`; a tap outside closes it. -->
<script>
  import { onMount } from 'svelte';
  let { out, onclose, children } = $props();
  let on = $state(false);
  onMount(() => { requestAnimationFrame(() => (on = true)); });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="sheet-wrap" class:on={on && !out} onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="sheet"><div class="grab"></div>{@render children()}</div>
</div>
