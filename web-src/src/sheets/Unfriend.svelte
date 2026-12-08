<script>
  import { t } from '../i18n.svelte.js';
  let { close, name } = $props();
</script>

<div class="form">
  <p class="hint">{t('fr.unfriendConfirm', { name })}</p>
  <button class="pill danger" onclick={() => close(true)}>{t('fr.unfriend')}</button>
</div>
