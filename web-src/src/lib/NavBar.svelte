<!-- Bottom tabs like CalJimi: diary, stats, + (capture), friends (red dot while a request waits), me. -->
<script module lang="ts">
  const COL = { mine: 0, history: 1, friend: 3, me: 4 }; // the + sits in column 2
  let prev = 0; // the tab bar is rebuilt per screen: slide the pill from the last tab
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { icon } from '../ui.ts';
  import { t } from '../i18n.svelte.ts';
  import { me } from '../store.svelte.ts';
  import { stale } from '../version.svelte.ts';

  let { active }: { active: 'mine' | 'history' | 'friend' | 'me' } = $props();
  const dot = $derived(me().incoming.length > 0);
  let at = $state(prev);
  onMount(() => {
    const col = COL[active];
    requestAnimationFrame(() => (at = prev = col));
  });
</script>

{#snippet tab(key: typeof active, href: string, svg: string, label: string)}
  <a class="tab" class:on={active === key} class:dot={(key === 'friend' && dot) || (key === 'me' && stale())} {href}><i>{@html svg}</i><span>{label}</span></a>
{/snippet}

<nav class="bar">
  <i class="ind" style="transform:translateX({at * 100}%)"></i>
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
    transform: translateZ(0); will-change: transform; /* own layer: stays still while the page scrolls */
  }
  .ind { position: absolute; left: 8px; top: 6px; bottom: calc(env(safe-area-inset-bottom) + 6px); width: calc((100% - 16px) / 5); border-radius: 16px; background: rgba(0,0,0,.05); transition: transform .45s cubic-bezier(.3,1.25,.5,1); pointer-events: none; }
  .tab { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 4px 0; color: #b3a99f; font-size: 11px; position: relative; }
  .tab :global(i) :global(svg) { width: 24px; height: 24px; }
  .tab.on { color: var(--ink); font-weight: 700; }
  .tab.on :global(i) { animation: pop .45s cubic-bezier(.3,1.5,.5,1) both; }
  .tab.dot::after { content: ''; position: absolute; top: 3px; left: calc(50% + 8px); width: 8px; height: 8px; border-radius: 50%; background: var(--red); box-shadow: 0 0 0 2px #fff; }
  .plus { justify-self: center; width: 64px; height: 46px; margin-bottom: 6px; border-radius: 999px; display: grid; place-items: center; background: var(--ink); color: #fff; box-shadow: 0 6px 16px rgba(0,0,0,.2); transform: translateY(-10px); }
  .plus:active { transform: translateY(-10px) scale(.94); }
  .plus :global(svg) { width: 24px; height: 24px; }
</style>
