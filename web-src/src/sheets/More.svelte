<script>
  import { api } from '../api.js';
  import { loadDay } from '../store.svelte.js';
  import { t } from '../i18n.svelte.js';
  import { sfx } from '../sound.js';

  let { close, m, uid, day } = $props();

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
