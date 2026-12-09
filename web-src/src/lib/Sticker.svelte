<!-- The sticker, or while it's still being cut out, the photo in a white frame. -->
<script lang="ts">
  import { stickerUrl, photoUrl } from '../api.ts';
  import type { Meal } from '../types.ts';

  let { meal, img = $bindable() }: { meal: Meal; img?: HTMLImageElement } = $props();
  const cutting = $derived(Date.now() / 1000 - meal.created_at < 180);
</script>

{#if meal.sticker}
  <img class="st" src={stickerUrl(meal.id, meal.created_at)} alt="" decoding="async" bind:this={img} />
{:else}
  <div class="ph" class:cutting><img src={photoUrl(meal.id, meal.created_at)} alt="" decoding="async" bind:this={img} /></div>
{/if}

<style>
  .ph.cutting::after {
    content: ''; position: absolute; inset: 0;
    background: linear-gradient(100deg, transparent 30%, rgba(255,255,255,.65) 50%, transparent 70%);
    background-size: 250% 100%; animation: shine 1.2s linear infinite;
  }
  @keyframes shine { from { background-position: 150% 0; } to { background-position: -100% 0; } }
</style>
