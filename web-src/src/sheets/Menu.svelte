<script>
  import { api } from '../api.js';
  import { S } from '../store.svelte.js';
  import { openSheet } from '../sheet.svelte.js';
  import { toast } from '../ui.js';
  import { t } from '../i18n.svelte.js';
  import { pushState, enablePush, disablePush, dropPush } from '../push.js';
  import { bgmOn, setBgm } from '../bgm.js';
  import { sfxOn, setSfx } from '../sound.js';
  import { installed, installFromMenu } from '../install.js';
  import LangSwitch from '../lib/LangSwitch.svelte';
  import GoalSheet from './Goal.svelte';

  let { close } = $props();
  let push = $state('');
  let bgm = $state(bgmOn());
  let sfxState = $state(sfxOn());
  pushState().then((s) => (push = s));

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
    const on = !S.me.remind;
    try {
      await api('/me/settings', { method: 'PUT', json: { remind: on, tz: -new Date().getTimezoneOffset() } });
      S.me.remind = on;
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

{#snippet state(on)}<span class="state {on ? 'on' : 'off'}">{t(on ? 'push.on' : 'push.off')}</span>{/snippet}

<div class="form">
  <h3>{S.me.nickname}<small class="muted"> @{S.me.name}</small></h3>
  <p class="hint">{S.me.friends.length ? t('withFriends', { n: S.me.friends.length }) : t('noFriend')}</p>
  <button class="row" onclick={() => { close(); location.hash = '#/friends'; }}>{t('friendsMenu')}</button>
  <button class="row" onclick={() => { close(); openSheet(GoalSheet); }}>{t('goalMenu')}</button>
  <button class="row" onclick={togglePush}>{t('push.row')}{#if push}<span class="state {push}">{push === 'on' ? t('push.on') : t('push.off')}</span>{/if}</button>
  <button class="row" onclick={() => { bgm = !bgm; setBgm(bgm); }}>{t('bgm.row')}{@render state(bgm)}</button>
  <button class="row" onclick={() => { sfxState = !sfxState; setSfx(sfxState); }}>{t('sfx.row')}{@render state(sfxState)}</button>
  <button class="row" onclick={toggleRemind}>{t('remind.row')}{@render state(S.me.remind)}</button>
  {#if !installed()}<button class="row" onclick={() => { close(); installFromMenu(); }}>{t('inst.menu')}</button>{/if}
  <LangSwitch after={close} />
  <button class="row danger" onclick={logout}>{t('logout')}</button>
</div>
