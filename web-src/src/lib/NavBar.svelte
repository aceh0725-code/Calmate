<!-- Bottom bar: my diary, +, friends (red dot while a friend request waits). -->
<script>
  import { icon } from '../ui.js';
  import { t } from '../i18n.svelte.js';
  import { S } from '../store.svelte.js';

  let { active } = $props();
  const dot = $derived(S.me.incoming.length > 0);
</script>

<nav class="bar">
  <a class="ibtn" class:on={active === 'mine' || active === 'history'} href="#/" aria-label={t('nav.mine')}>{@html icon.note}</a>
  <a class="plus" href="#/capture" aria-label={t('nav.add')}>{@html icon.plus}</a>
  <a class="ibtn" class:on={active === 'friend'} class:dot href="#/friend" aria-label={t('nav.friend')}>{@html icon.friends}</a>
</nav>
