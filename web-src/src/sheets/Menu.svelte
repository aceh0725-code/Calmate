<script lang="ts">
  import { api } from '../api.ts';
  import { me } from '../store.svelte.ts';
  import { openLazy } from '../sheet.svelte.ts';
  import { SHEETS } from '../lazy.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { pushState, enablePush, disablePush, dropPush } from '../push.ts';
  import { bgmOn, setBgm } from '../bgm.ts';
  import { sfxOn, setSfx } from '../sound.ts';
  import { installed, installFromMenu } from '../install.ts';
  import { APP_VERSION, serverVersion, hardRefresh } from '../version.ts';
  import LangSwitch from '../lib/LangSwitch.svelte';
  import type { SheetProps } from '../sheet.svelte.ts';

  let { close }: SheetProps = $props();
  let push = $state<Awaited<ReturnType<typeof pushState>> | ''>('');
  let bgm = $state(bgmOn());
  let sfxState = $state(sfxOn());
  pushState().then((s) => (push = s));
  let server = $state('');
  serverVersion().then((v) => (server = v.trim()));

  async function togglePush() {
    const st = push;
    if (st === 'ios' || st === 'unsupported' || st === 'denied') return toast(t('push.' + st));
    try {
      if (st === 'on') await disablePush();
      else if (!(await enablePush())) toast(t('push.denied'));
    } catch (e) {
      console.warn('push', e);
      toast(t('push.fail'));
    }
    push = await pushState();
  }

  /** Meal reminders at 9:30, 13:00 and 19:30 when that meal isn't logged yet (needs push on). */
  async function toggleRemind() {
    const on = !me().remind;
    try {
      await api('/me/settings', { method: 'PUT', json: { remind: on, tz: -new Date().getTimezoneOffset() } });
      me().remind = on;
      if (on && (await pushState()) !== 'on') toast(t('remind.needPush'));
    } catch {
      toast(t('saveFail'));
    }
  }

  async function logout() {
    await dropPush();
    await api('/logout', { method: 'POST' }).catch(() => {});
    location.hash = '#/';
    location.reload();
  }
</script>

{#snippet state(on: boolean)}<span class="state {on ? 'on' : 'off'}">{t(on ? 'push.on' : 'push.off')}</span>{/snippet}

<div class="form">
  <h3>{me().nickname}<small class="muted"> @{me().name}</small></h3>
  <p class="hint">{me().friends.length ? t('withFriends', { n: me().friends.length }) : t('noFriend')}</p>
  <button class="row" onclick={() => { close(); location.hash = '#/friends'; }}>{t('friendsMenu')}</button>
  <button class="row" onclick={() => { close(); openLazy(SHEETS.goal); }}>{t('goalMenu')}</button>
  <button class="row" onclick={togglePush}>{t('push.row')}{#if push}<span class="state {push}">{push === 'on' ? t('push.on') : t('push.off')}</span>{/if}</button>
  <button class="row" onclick={() => { bgm = !bgm; setBgm(bgm); }}>{t('bgm.row')}{@render state(bgm)}</button>
  <button class="row" onclick={() => { sfxState = !sfxState; setSfx(sfxState); }}>{t('sfx.row')}{@render state(sfxState)}</button>
  <button class="row" onclick={toggleRemind}>{t('remind.row')}{@render state(me().remind)}</button>
  {#if !installed()}<button class="row" onclick={() => { close(); installFromMenu(); }}>{t('inst.menu')}</button>{/if}
  <LangSwitch after={close} />
  <button class="row danger" onclick={logout}>{t('logout')}</button>
  <button class="ver" onclick={hardRefresh}>{t('ver.app')} v{APP_VERSION}{#if server} · {t('ver.server')} v{server}{/if}{#if server && server !== APP_VERSION} · {t('ver.old')}{:else} · {t('ver.tap')}{/if}</button>
</div>

<style>
  .ver { display: block; margin: 14px auto 0; font-size: 12px; color: var(--gray); }
  .muted { color: var(--gray); font-weight: 400; font-size: 13px; }
  .row .state { float: right; color: var(--gray); font-size: 13px; }
  .row .state.on { color: #3c7a1d; font-weight: 600; }
</style>
