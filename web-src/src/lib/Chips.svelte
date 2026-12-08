<!-- One-of chips (meal type, exercise, fasting plan). -->
<script>
  let { options, value = $bindable(), label, wrap = false } = $props();
</script>

<div class="chips" class:wrap>
  {#each options as o (o)}
    <button type="button" class:on={o === value} onclick={() => (value = o)}>{label(o)}</button>
  {/each}
</div>
