<script lang="ts">
  import { api } from '../api.ts';
  import { S, dayData, loadDay, me } from '../store.svelte.ts';
  import { icon } from '../ui.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { sfx } from '../sound.ts';
  import { EXERCISES } from '../tools.ts';
  import Chips from '../lib/Chips.svelte';
  import type { SheetProps } from '../sheet.svelte.ts';
  import type { Exercise } from '../types.ts';

  let { close }: SheetProps = $props();
  let kind = $state('walk');
  let min = $state(30);
  const list = $derived(dayData(me().id, S.day)?.exercises || []);
  let gone = $state(new Set<number>());

  async function remove(e: Exercise) {
    gone = new Set(gone).add(e.id);
    await api(`/exercises/${e.id}`, { method: 'DELETE' }).catch(() => toast(t('saveFail')));
    loadDay(me().id, S.day, true);
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    try {
      const r = await api<{ kcal: number }>('/exercises', { method: 'POST', json: { day: S.day, kind, minutes: +min } });
      sfx('success');
      toast(t('ex.done', { kcal: r.kcal }));
      close();
      loadDay(me().id, S.day, true);
    } catch {
      sfx('oops');
      toast(t('ex.bad'));
    }
  }
</script>

<form class="form" onsubmit={submit}>
  <h3>{t('ex.title')}</h3>
  {#if list.some((x) => !gone.has(x.id))}
    <div class="exlist">
      {#each list.filter((x) => !gone.has(x.id)) as x (x.id)}
        <div class="exrow">
          <span>{t('ex.' + x.kind)}<small> {x.minutes}{t('min')}</small></span><b>−{Math.round(x.kcal)} kcal</b>
          <button type="button" class="x" aria-label={t('delete')} onclick={() => remove(x)}>{@html icon.close}</button>
        </div>
      {/each}
    </div>
  {/if}
  <Chips options={EXERCISES} bind:value={kind} label={(k) => t('ex.' + k)} wrap />
  <label><span>{t('ex.minutes')}</span><input type="number" inputmode="numeric" min="1" max="600" bind:value={min} />{t('min')}</label>
  <p class="hint">{t('ex.hint')}</p>
  <button class="pill">{t('ex.add')}</button>
</form>

<style>
  .exlist { display: flex; flex-direction: column; gap: 4px; }
  .exrow { display: flex; align-items: center; gap: 8px; padding: 6px 0; border-bottom: 1px dashed var(--line); }
  .exrow :global(span) { flex: 1; }
   .exrow :global(small) { color: var(--gray); }
   .exrow :global(b) { color: #3b8fc8; font-size: 13px; }
  .exrow .x :global(svg) { width: 16px; height: 16px; color: var(--gray); }
</style>
