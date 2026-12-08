<!-- Today's weight (0 clears it) and the target; resolves with { weight } for the day. -->
<script>
  import { api } from '../api.js';
  import { S } from '../store.svelte.js';
  import { toast } from '../ui.js';
  import { t } from '../i18n.svelte.js';

  let { close, weight } = $props();
  let w = $state(weight ?? '');
  let goal = $state(S.me.weight_goal ?? '');

  function submit(e) {
    e.preventDefault();
    close({ weight: +w || 0 });
    const g = +goal || null;
    if (g !== S.me.weight_goal) {
      api('/me/settings', { method: 'PUT', json: { weight_goal: g || 0 } }).then(() => { S.me.weight_goal = g; }, () => toast(t('saveFail')));
    }
  }
</script>

<form class="form" onsubmit={submit}>
  <h3>{t('weight.title')}</h3>
  <p class="hint">{t('weight.hint')}</p>
  <label><span>{t('weight')}</span><input type="number" inputmode="decimal" step="any" min="0" max="400" bind:value={w} />kg</label>
  <label><span>{t('weight.goal')}</span><input type="number" inputmode="decimal" step="any" min="0" max="400" bind:value={goal} />kg</label>
  <button class="pill">{t('save')}</button>
</form>
