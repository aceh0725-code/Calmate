<!-- 한국어 · 中文 toggle; every screen follows at once. -->
<script lang="ts">
  import { S } from '../store.svelte.ts';
  import { lang, setLang, LANGS } from '../i18n.svelte.ts';
  import { syncPush } from '../push.ts';

  let { after }: { after?: () => void } = $props();
</script>

<div class="lang">
  {#each LANGS as [k, label] (k)}
    <button type="button" class:on={k === lang()} onclick={() => { setLang(k); after?.(); if (S.me) syncPush(); }}>{label}</button>
  {/each}
</div>
