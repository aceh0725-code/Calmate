<!--
  CalJimi-style account screen: id + password, or sign up with a nickname too.
  No email: a forgotten password is reset by the admin on the NAS.
-->
<script lang="ts">
  import { start } from '../store.svelte.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { sfx } from '../sound.ts';
  import LangSwitch from '../lib/LangSwitch.svelte';
  import { api, HttpError } from '../api.ts';

  let signingUp = $state(false);
  let id = $state(''), nick = $state(''), pw = $state('');

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const name = id.trim().toLowerCase();
    try {
      if (signingUp) {
        const problem = !/^[a-z0-9_]{3,20}$/.test(name) ? 'su.badId' : !nick.trim() ? 'su.badNick' : pw.length < 8 ? 'su.shortPw' : null;
        if (problem) return toast(t(problem));
        await api('/signup', { method: 'POST', json: { name, nickname: nick.trim(), password: pw } });
      } else {
        await api('/login', { method: 'POST', json: { name, password: pw } });
      }
      signingUp = false;
      await start();
    } catch (err) {
      sfx('oops');
      const status = err instanceof HttpError ? err.status : 0;
      toast(status === 401 ? t('loginFail') : status === 409 ? t('su.taken') : status === 400 ? t('su.badId') : t('noServer'));
    }
  }
</script>

<form class="login" onsubmit={submit}>
  <div class="logo big">calmate</div>
  <p class="pen sub">{t('tagline')}</p>
  <input placeholder={t('loginId')} autocomplete="username" autocapitalize="off" spellcheck="false" maxlength="20" bind:value={id} />
  {#if signingUp}<input placeholder={t('nickname')} autocomplete="nickname" maxlength="20" bind:value={nick} />{/if}
  <input placeholder={t('password')} type="password" autocomplete={signingUp ? 'new-password' : 'current-password'} bind:value={pw} />
  <button class="pill">{signingUp ? t('signup') : t('start')}</button>
  <button type="button" class="link" onclick={() => (signingUp = !signingUp)}>{signingUp ? t('haveAccount') : t('newHere')}</button>
  {#if !signingUp}<p class="forgot">{t('forgot')}</p>{/if}
  <LangSwitch />
</form>

<style>
  .logo.big { font-size: 64px; -webkit-text-stroke-width: 8px; text-align: center; margin-bottom: 6px; }
  .login { max-width: 360px; margin: 0 auto; padding: 18vh 24px 40px; display: flex; flex-direction: column; gap: 12px; }
  .login .sub { text-align: center; color: var(--brown); font-size: 22px; margin: 0 0 18px; }
  .login .link { color: #3c7a1d; font-size: 14px; padding: 6px; }
  .login .forgot { text-align: center; color: var(--gray); font-size: 12px; margin: 0; }
</style>
