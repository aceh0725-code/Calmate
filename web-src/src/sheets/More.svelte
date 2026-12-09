<script lang="ts">
  import { api } from '../api.ts';
  import { loadDay } from '../store.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { sfx } from '../sound.ts';
  import type { SheetProps } from '../sheet.svelte.ts';
  import type { Meal } from '../types.ts';

  let { close, m, uid, day }: SheetProps & { m: Meal; uid: number; day: string } = $props();

  let ask = $state(false); // the delete button turns into the question here, no browser dialog

  async function del() {
    await api(`/meals/${m.id}`, { method: 'DELETE' });
    sfx('trash');
    close();
    await loadDay(uid, day, true);
    history.back();
  }
</script>

<div class="form">
  {#if ask}
    <p class="hint">{t('delConfirm')}</p>
    <button class="pill danger" onclick={del}>{t('delete')}</button>
    <button class="row" onclick={() => close()}>{t('cancel')}</button>
  {:else}
    <button class="row danger" onclick={() => (ask = true)}>{t('delete')}</button>
  {/if}
</div>

<style>
  .pill.danger { background: var(--red); color: #fff; }
</style>
