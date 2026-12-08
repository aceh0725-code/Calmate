<!-- CalJimi-style: set my goal and my friends' goals in one place. -->
<script>
  import { api } from '../api.js';
  import { S, reloadMe } from '../store.svelte.js';
  import { toast } from '../ui.js';
  import { t } from '../i18n.svelte.js';

  let { close } = $props();
  let mine = $state(S.me.kcal_goal);
  let theirs = $state(S.me.friends.map((f) => ({ f, v: f.kcal_goal })));

  async function submit(e) {
    e.preventDefault();
    try {
      const set = (id, v, old) => +v !== old && api(`/users/${id}/goal`, { method: 'PUT', json: { kcal_goal: +v } });
      await set(S.me.id, mine, S.me.kcal_goal);
      for (const x of theirs) await set(x.f.id, x.v, x.f.kcal_goal);
      await reloadMe();
      close();
    } catch {
      toast(t('goalRange'));
    }
  }
</script>

<form class="form" onsubmit={submit}>
  <h3>{t('goalTitle')}</h3>
  {#if theirs.length}<p class="hint">{t('goalHint')}</p>{/if}
  <label><span>{S.me.nickname}{t('meSuffix')}</span><input type="number" inputmode="numeric" bind:value={mine} />kcal</label>
  {#each theirs as x (x.f.id)}
    <label><span>{x.f.nickname}</span><input type="number" inputmode="numeric" bind:value={x.v} />kcal</label>
  {/each}
  <button class="pill">{t('save')}</button>
</form>
