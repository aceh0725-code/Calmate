<!-- Bottom bar: my diary, +, friends (red dot while a friend request waits). -->
<script lang="ts">
  import { icon } from '../ui.ts';
  import { t } from '../i18n.svelte.ts';
  import { me } from '../store.svelte.ts';

  let { active }: { active: 'mine' | 'history' | 'friend' } = $props();
  const dot = $derived(me().incoming.length > 0);
</script>

<nav class="bar">
  <a class="ibtn" class:on={active === 'mine' || active === 'history'} href="#/" aria-label={t('nav.mine')}>{@html icon.note}</a>
  <a class="plus" href="#/capture" aria-label={t('nav.add')}>{@html icon.plus}</a>
  <a class="ibtn" class:on={active === 'friend'} class:dot href="#/friend" aria-label={t('nav.friend')}>{@html icon.friends}</a>
</nav>

<style>
  /* bottom bar: icon, + pill, icon */
  .bar {
    position: fixed; left: 50%; transform: translateX(-50%); bottom: calc(env(safe-area-inset-bottom) + 12px);
    display: flex; align-items: center; gap: 34px; padding: 6px 10px; border-radius: 999px;
    background: rgba(255,255,255,.82); backdrop-filter: blur(12px); -webkit-backdrop-filter: blur(12px); box-shadow: var(--shadow);
  }
  .plus { width: 76px; height: 46px; border-radius: 999px; display: grid; place-items: center; background: #fff; box-shadow: 0 4px 14px rgba(0,0,0,.14); color: var(--ink); }
</style>
