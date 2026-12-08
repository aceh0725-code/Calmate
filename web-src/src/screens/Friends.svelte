<!--
  Add / manage friends, laid out like CalJimi's invite sheet: an intro note,
  my invite code card (copy, share), the friend's code field and a big button.
  Below: requests waiting for me, requests I sent, and my friends.
-->
<script lang="ts">
  import { api, HttpError } from '../api.ts';
  import { reloadMe, go, me } from '../store.svelte.ts';
  import { openSheet } from '../sheet.svelte.ts';
  import { icon } from '../ui.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { sfx } from '../sound.ts';
  import UnfriendSheet from '../sheets/Unfriend.svelte';
  import type { Friend } from '../types.ts';
  import type { Snippet } from 'svelte';

  let code = $state('');

  /** Runs a friend action, then says `ok` (or what `ok` makes of the reply) and reloads the lists. */
  async function act<R>(fn: () => Promise<R>, ok?: string | ((r: R) => string)) {
    try {
      const r = await fn();
      if (ok) {
        sfx('success');
        toast(typeof ok === 'function' ? ok(r) : ok);
      }
    } catch (e) {
      sfx('oops');
      const status = e instanceof HttpError ? e.status : 0;
      toast(status === 404 ? t('fr.noCode') : status === 400 ? t('fr.own') : status === 409 ? t('fr.already') : t('fr.fail'));
    }
    await reloadMe().catch(() => {});
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const c = code.trim().toUpperCase();
    if (c.length !== 6) return toast(t('fr.noCode'));
    act(() => api<{ status: 'friends' | 'sent' }>('/friends/requests', { method: 'POST', json: { code: c } }),
      (r) => (r.status === 'friends' ? t('fr.became') : t('fr.sent')));
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(me().code);
      toast(t('fr.copied'));
    } catch {
      toast(me().code);
    }
  }
  const share = () => navigator.share({ text: t('fr.shareText', { code: me().code }) }).catch(() => {});

  async function unfriend(f: Friend) {
    if (await openSheet(UnfriendSheet, { name: f.nickname })) act(() => api(`/friends/${f.id}`, { method: 'DELETE' }));
  }
</script>

{#snippet person(nickname: string, acts: Snippet)}
  <div class="frow"><div class="avatar sm">{@html icon.user}</div><b>{nickname}</b><div class="acts">{@render acts()}</div></div>
{/snippet}

<main class="friends">
  <header class="top">
    <button class="ibtn" aria-label={t('back')} onclick={() => (history.length > 1 ? history.back() : go('#/friend'))}>{@html icon.back}</button>
    <span class="top-title">{t('fr.title')}</span>
    <span class="ibtn"></span>
  </header>
  <p class="intro">{t('fr.intro')}</p>
  <div class="code-card">
    <small>{t('fr.myCode')}</small>
    <div class="code-row">
      <b class="code pen">{me().code}</b>
      <button class="ibtn sm" aria-label={t('fr.copy')} onclick={copy}>{@html icon.copy}</button>
      {#if 'share' in navigator}<button class="ibtn sm" aria-label={t('fr.share')} onclick={share}>{@html icon.share}</button>{/if}
    </div>
  </div>
  <form class="code-form" onsubmit={submit}>
    <input class="code-in" placeholder={t('fr.input')} maxlength="6" autocapitalize="characters" autocomplete="off" spellcheck="false" bind:value={code} />
    <button class="pill">{t('fr.send')}</button>
  </form>
  {#if me().incoming.length}
    <section class="flist">
      <h4>{t('fr.incoming')}</h4>
      {#each me().incoming as q (q.id)}
        {#snippet acts()}
          <button class="mini ok" onclick={() => act(() => api(`/friends/requests/${q.id}/accept`, { method: 'POST' }), t('fr.nowFriends', { name: q.user.nickname }))}>{t('fr.accept')}</button>
          <button class="mini" onclick={() => act(() => api(`/friends/requests/${q.id}`, { method: 'DELETE' }))}>{t('fr.decline')}</button>
        {/snippet}
        {@render person(q.user.nickname, acts)}
      {/each}
    </section>
  {/if}
  {#if me().outgoing.length}
    <section class="flist">
      <h4>{t('fr.outgoing')}</h4>
      {#each me().outgoing as q (q.id)}
        {#snippet acts()}
          <small>{t('fr.waiting')}</small>
          <button class="mini" onclick={() => act(() => api(`/friends/requests/${q.id}`, { method: 'DELETE' }))}>{t('fr.cancel')}</button>
        {/snippet}
        {@render person(q.user.nickname, acts)}
      {/each}
    </section>
  {/if}
  <section class="flist">
    <h4>{t('fr.list')}</h4>
    {#each me().friends as f (f.id)}
      {#snippet acts()}<button class="mini" onclick={() => unfriend(f)}>{t('fr.unfriend')}</button>{/snippet}
      {@render person(f.nickname, acts)}
    {:else}
      <p class="hint">{t('fr.none')}</p>
    {/each}
  </section>
</main>
