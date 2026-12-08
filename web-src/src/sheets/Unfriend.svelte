<script lang="ts">
  import { t } from '../i18n.svelte.ts';
  import type { SheetProps } from '../sheet.svelte.ts';
  let { close, name }: SheetProps<boolean> & { name: string } = $props();
</script>

<div class="form">
  <p class="hint">{t('fr.unfriendConfirm', { name })}</p>
  <button class="pill danger" onclick={() => close(true)}>{t('fr.unfriend')}</button>
</div>

<style>
  .pill.danger { background: var(--red); color: #fff; }
</style>
