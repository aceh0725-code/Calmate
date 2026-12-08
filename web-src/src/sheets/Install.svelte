<!-- "Install as an app": Chrome-family browsers get a button, iPhone the Share → Add to Home Screen steps. -->
<script>
  import { icon } from '../ui.js';
  import { t } from '../i18n.svelte.js';

  let { close, ios } = $props();
</script>

<div class="form install">
  <img class="inst-icon" src="/icon-192.png" alt="" />
  <h3>{t(ios ? 'inst.iosTitle' : 'inst.title')}</h3>
  <p class="hint">{t('inst.body')}</p>
  {#if ios}
    <ol class="inst-steps">
      <li><i>{@html icon.share}</i>{t('inst.ios1')}</li>
      <li><i>{@html icon.plus}</i>{t('inst.ios2')}</li>
      <li>{t('inst.ios3')}</li>
    </ol>
  {:else}
    <button class="pill" onclick={() => close('go')}>{t('inst.go')}</button>
  {/if}
  <button class="ghost" onclick={() => close('later')}>{t(ios ? 'inst.ok' : 'inst.later')}</button>
</div>
