<!-- Hash router (#/, #/friend, #/friends, #/history, #/report, #/meal/ID, #/capture[/ID]) and the sheets above it. -->
<script lang="ts">
  import { S } from './store.svelte.ts';
  import { sheets, closeSheet } from './sheet.svelte.ts';
  import SheetFrame from './lib/SheetFrame.svelte';
  import Toast from './lib/Toast.svelte';
  import Login from './screens/Login.svelte';
  import Home from './screens/Home.svelte';
  import Friend from './screens/Friend.svelte';
  import Friends from './screens/Friends.svelte';
  import History from './screens/History.svelte';
  import Report from './screens/Report.svelte';
  import Detail from './screens/Detail.svelte';
  import Capture from './screens/Capture.svelte';

  const parts = $derived(S.route.split('/'));
  const name = $derived(parts[1] || '');
  const arg = $derived(+parts[2] || 0);

  // Scroll to top only when the route changes, not on data refresh.
  $effect(() => {
    S.route;
    window.scrollTo(0, 0);
  });
</script>

{#if !S.me}
  <Login />
{:else if name === 'friend'}
  <Friend />
{:else if name === 'friends'}
  <Friends />
{:else if name === 'history'}
  <History />
{:else if name === 'report'}
  <Report />
{:else if name === 'meal'}
  {#key arg}<Detail id={arg} />{/key}
{:else if name === 'capture'}
  {#key arg}<Capture forFriend={arg} />{/key}
{:else}
  <Home />
{/if}

{#each sheets as s (s.id)}
  <SheetFrame out={s.out} onclose={() => closeSheet(s.id)}>
    <s.Comp {...s.props} close={(v: unknown) => closeSheet(s.id, v)} />
  </SheetFrame>
{/each}

<Toast />
