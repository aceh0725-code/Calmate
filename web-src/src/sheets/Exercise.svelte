<script>
  import { api } from '../api.js';
  import { S, dayData, loadDay } from '../store.svelte.js';
  import { icon, toast } from '../ui.js';
  import { t } from '../i18n.svelte.js';
  import { sfx } from '../sound.js';
  import { EXERCISES } from '../tools.js';
  import Chips from '../lib/Chips.svelte';

  let { close } = $props();
  let kind = $state('walk');
  let min = $state(30);
  const list = $derived(dayData(S.me.id, S.day)?.exercises || []);
  let gone = $state(new Set());

  async function remove(e) {
    gone = new Set(gone).add(e.id);
    await api(`/exercises/${e.id}`, { method: 'DELETE' }).catch(() => toast(t('saveFail')));
    loadDay(S.me.id, S.day, true);
  }

  async function submit(e) {
    e.preventDefault();
    try {
      const r = await api('/exercises', { method: 'POST', json: { day: S.day, kind, minutes: +min } });
      sfx('success');
      toast(t('ex.done', { kcal: r.kcal }));
      close();
      loadDay(S.me.id, S.day, true);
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
