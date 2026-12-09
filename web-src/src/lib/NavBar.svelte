<!-- Bottom tabs like CalJimi: diary, stats, + (capture), friends (red dot while a request waits), me. -->
<script lang="ts">
  import { icon } from '../ui.ts';
  import { t } from '../i18n.svelte.ts';
  import { me } from '../store.svelte.ts';

  let { active }: { active: 'mine' | 'history' | 'friend' | 'me' } = $props();
  const dot = $derived(me().incoming.length > 0);
</script>

{#snippet tab(key: typeof active, href: string, svg: string, label: string)}
  <a class="tab" class:on={active === key} class:dot={key === 'friend' && dot} {href}><i>{@html svg}</i><span>{label}</span></a>
{/snippet}

<nav class="bar">
  {@render tab('mine', '#/', icon.note, t('tab.log'))}
  {@render tab('history', '#/history', icon.chart, t('tab.stats'))}
  <a class="plus" href="#/capture" aria-label={t('nav.add')}>{@html icon.plus}</a>
  {@render tab('friend', '#/friend', icon.friends, t('tab.friend'))}
  {@render tab('me', '#/me', icon.user, t('tab.me'))}
</nav>

<style>
  .bar {
    position: fixed; left: 0; right: 0; bottom: 0; z-index: 20; display: grid; grid-template-columns: repeat(5, 1fr); align-items: end;
    max-width: 520px; margin: 0 auto; padding: 6px 8px calc(env(safe-area-inset-bottom) + 6px);
    background: rgba(255,255,255,.9); backdrop-filter: blur(12px); -webkit-backdrop-filter: blur(12px);
    border-radius: 22px 22px 0 0; box-shadow: 0 -4px 18px rgba(0,0,0,.06);
  }
  .tab { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 4px 0; color: #b3a99f; font-size: 11px; position: relative; }
  .tab :global(i) :global(svg) { width: 24px; height: 24px; }
  .tab.on { color: var(--ink); font-weight: 700; }
  .tab.dot::after { content: ''; position: absolute; top: 3px; left: calc(50% + 8px); width: 8px; height: 8px; border-radius: 50%; background: var(--red); box-shadow: 0 0 0 2px #fff; }
  .plus { justify-self: center; width: 64px; height: 46px; margin-bottom: 6px; border-radius: 999px; display: grid; place-items: center; background: var(--ink); color: #fff; box-shadow: 0 6px 16px rgba(0,0,0,.2); transform: translateY(-10px); }
  .plus :global(svg) { width: 24px; height: 24px; }
</style>
