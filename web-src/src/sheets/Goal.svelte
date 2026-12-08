<!-- CalJimi-style: set my goal and my friends' goals in one place. -->
<script lang="ts">
  import { api } from '../api.ts';
  import { reloadMe, me } from '../store.svelte.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import type { SheetProps } from '../sheet.svelte.ts';

  let { close }: SheetProps = $props();
  let mine = $state(me().kcal_goal);
  let theirs = $state(me().friends.map((f) => ({ f, v: f.kcal_goal })));

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    try {
      const set = (id: number, v: number, old: number) => +v !== old && api(`/users/${id}/goal`, { method: 'PUT', json: { kcal_goal: +v } });
      await set(me().id, mine, me().kcal_goal);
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
  <label><span>{me().nickname}{t('meSuffix')}</span><input type="number" inputmode="numeric" bind:value={mine} />kcal</label>
  {#each theirs as x (x.f.id)}
    <label><span>{x.f.nickname}</span><input type="number" inputmode="numeric" bind:value={x.v} />kcal</label>
  {/each}
  <button class="pill">{t('save')}</button>
</form>
