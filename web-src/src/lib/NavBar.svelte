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
