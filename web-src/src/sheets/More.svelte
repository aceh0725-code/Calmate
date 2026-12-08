<script lang="ts">
  import { api } from '../api.ts';
  import { loadDay } from '../store.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { sfx } from '../sound.ts';
  import type { SheetProps } from '../sheet.svelte.ts';
  import type { Meal } from '../types.ts';

  let { close, m, uid, day }: SheetProps & { m: Meal; uid: number; day: string } = $props();

  async function del() {
    if (!confirm(t('delConfirm'))) return;
    await api(`/meals/${m.id}`, { method: 'DELETE' });
    sfx('trash');
    close();
    await loadDay(uid, day, true);
    history.back();
  }
</script>

<div class="form"><button class="row danger" onclick={del}>{t('delete')}</button></div>
