<!-- "Install as an app": Chrome-family browsers get a button, iPhone the Share → Add to Home Screen steps. -->
<script lang="ts">
  import { icon } from '../ui.ts';
  import { t } from '../i18n.svelte.ts';
  import type { SheetProps } from '../sheet.svelte.ts';

  let { close, ios }: SheetProps<'go' | 'later'> & { ios: boolean } = $props();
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

<style>
  .inst-icon { width: 64px; height: 64px; border-radius: 16px; box-shadow: var(--shadow); margin-top: 6px; }
  .install .pill, .install .ghost { align-self: stretch; }
  .inst-steps { text-align: left; margin: 4px 0; padding-left: 20px; display: flex; flex-direction: column; gap: 10px; align-self: stretch; }
  .inst-steps :global(i) { display: inline-flex; width: 22px; height: 22px; vertical-align: -5px; margin-right: 6px; color: #1a7cf0; }
</style>
