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

<style>
  /* language toggle (menu + login) */
  .lang { display: flex; justify-content: center; gap: 6px; padding: 10px 0; }
  .lang :global(button) { padding: 6px 14px; border-radius: 999px; background: #fff; box-shadow: inset 0 0 0 1.5px var(--line); color: #8a7f75; font-weight: 600; font-size: 13px; }
  .lang button.on { background: var(--ink); color: #fff; box-shadow: none; }
</style>
