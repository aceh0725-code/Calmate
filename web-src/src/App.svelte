<!-- Hash router (#/, #/friend, #/friends, #/history, #/report, #/me, #/meal/ID, #/capture[/ID]) and the sheets above it. -->
<script lang="ts">
  import { S } from './store.svelte.ts';
  import { sheets, closeSheet } from './sheet.svelte.ts';
  import SheetFrame from './lib/SheetFrame.svelte';
  import Toast from './lib/Toast.svelte';
  import Login from './screens/Login.svelte';
  import Home from './screens/Home.svelte';
  import { SCREENS, preload } from './lazy.ts';
  import type { Component } from 'svelte';

  const parts = $derived(S.route.split('/'));
  const name = $derived(parts[1] || '');
  const arg = $derived(+parts[2] || 0);

  // Screens past home load on first visit; a loaded one renders at once on later visits.
  type Name = keyof typeof SCREENS;
  const loaded = $state<Partial<Record<Name, Component<any>>>>({});
  const lazy = $derived(name in SCREENS ? (name as Name) : null);
  $effect(() => {
    const n = lazy;
    if (n && !loaded[n]) SCREENS[n]().then((m) => (loaded[n] = m.default));
  });
  const Screen = $derived(lazy ? loaded[lazy] : undefined);
  const props = $derived(lazy === 'meal' ? { id: arg } : lazy === 'capture' ? { forFriend: arg } : {});
  preload();

  // Scroll to top only when the route changes, not on data refresh.
  $effect(() => {
    S.route;
    window.scrollTo(0, 0);
  });
</script>

{#if !S.me}
  <Login />
{:else if !lazy}
  <Home />
{:else if Screen}
  {#key S.route}<Screen {...props} />{/key}
{/if}

{#each sheets as s (s.id)}
  <SheetFrame out={s.out} onclose={() => closeSheet(s.id)}>
    <s.Comp {...s.props} close={(v: unknown) => closeSheet(s.id, v)} />
  </SheetFrame>
{/each}

<Toast />
