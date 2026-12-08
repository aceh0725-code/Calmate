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

<style>
  .friends .intro { background: var(--green-soft); color: #3c7a1d; border-radius: 16px; padding: 12px 14px; font-size: 14px; margin: 6px 0 14px; }
  .code-card { background: linear-gradient(180deg, #f2fbe8, #fff); border-radius: 22px; padding: 16px 18px; box-shadow: var(--shadow); text-align: center; }
  .code-card :global(small) { color: var(--gray); }
  .code-row { display: flex; align-items: center; justify-content: center; gap: 4px; margin-top: 4px; }
  .code { font-size: 44px; font-weight: 400; letter-spacing: .12em; color: var(--ink); line-height: 1.1; }
  .ibtn.sm { width: 36px; height: 36px; color: var(--brown); }
  .ibtn.sm :global(svg), .avatar.sm :global(svg) { width: 20px; height: 20px; }
  .code-form { display: flex; flex-direction: column; gap: 10px; margin: 16px 0 6px; }
  .code-in { text-align: center; letter-spacing: .2em; text-transform: uppercase; font-size: 18px; }
  .code-in:placeholder-shown { letter-spacing: normal; font-size: 15px; }
  .code-form .pill { background: var(--green); }
  .flist { margin-top: 18px; display: flex; flex-direction: column; gap: 8px; }
  .flist :global(h4) { margin: 0 0 2px; font-size: 14px; color: var(--brown); }
  .frow { display: flex; align-items: center; gap: 10px; background: var(--card); border-radius: 16px; padding: 10px 12px; box-shadow: 0 2px 8px rgba(80,60,40,.06); }
  .frow :global(b) { flex: 1; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .frow .acts { display: flex; align-items: center; gap: 6px; }
  .frow :global(small) { color: var(--gray); font-size: 12px; }
  .avatar.sm { width: 34px; height: 34px; border-radius: 50%; background: var(--green-soft); display: grid; place-items: center; color: #3c7a1d; flex: none; }
  .mini { padding: 6px 12px; border-radius: 999px; background: #fff; box-shadow: inset 0 0 0 1.5px var(--line); font-size: 13px; font-weight: 600; color: #8a7f75; }
  .mini.ok { background: var(--green); color: #fff; box-shadow: none; }
</style>
