<!-- 한국어 · 中文 toggle; every screen follows at once. -->
<script>
  import { S } from '../store.svelte.js';
  import { lang, setLang, LANGS } from '../i18n.svelte.js';
  import { syncPush } from '../push.js';

  let { after = null } = $props();
</script>

<div class="lang">
  {#each LANGS as [k, label] (k)}
    <button type="button" class:on={k === lang()} onclick={() => { setLang(k); after?.(); if (S.me) syncPush(); }}>{label}</button>
  {/each}
</div>
