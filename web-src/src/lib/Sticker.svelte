<!-- The sticker, or while it's still being cut out, the photo in a white frame. -->
<script lang="ts">
  import { stickerUrl, photoUrl } from '../api.ts';
  import type { Meal } from '../types.ts';

  let { meal, img = $bindable() }: { meal: Meal; img?: HTMLImageElement } = $props();
  const cutting = $derived(Date.now() / 1000 - meal.created_at < 180);
</script>

{#if meal.sticker}
  <img class="st" src={stickerUrl(meal.id)} alt="" decoding="async" bind:this={img} />
{:else}
  <div class="ph" class:cutting><img src={photoUrl(meal.id)} alt="" decoding="async" bind:this={img} /></div>
{/if}
