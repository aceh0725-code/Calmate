<!-- Today's weight (0 clears it) and the target; resolves with { weight } for the day. -->
<script lang="ts">
  import { api } from '../api.ts';
  import { me } from '../store.svelte.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import type { SheetProps } from '../sheet.svelte.ts';

  let { close, weight }: SheetProps<{ weight: number }> & { weight: number | null } = $props();
  let w = $state<number | ''>(weight ?? '');
  let goal = $state<number | ''>(me().weight_goal ?? '');

  function submit(e: SubmitEvent) {
    e.preventDefault();
    close({ weight: +w || 0 });
    const g = +goal || null;
    if (g !== me().weight_goal) {
      api('/me/settings', { method: 'PUT', json: { weight_goal: g || 0 } }).then(() => { me().weight_goal = g; }, () => toast(t('saveFail')));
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
