<!-- One-of chips (meal type, exercise, fasting plan). -->
<script lang="ts" generics="T extends string | number">
  interface Props { options: T[]; value: T; label: (o: T) => string; wrap?: boolean }
  let { options, value = $bindable(), label, wrap = false }: Props = $props();
</script>

<div class="chips" class:wrap>
  {#each options as o (o)}
    <button type="button" class:on={o === value} onclick={() => (value = o)}>{label(o)}</button>
  {/each}
</div>
