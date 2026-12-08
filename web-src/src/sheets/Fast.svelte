<script>
  import { api } from '../api.js';
  import { S, reloadMe } from '../store.svelte.js';
  import { toast } from '../ui.js';
  import { t } from '../i18n.svelte.js';
  import { sfx } from '../sound.js';
  import { fasting, hm, FASTS } from '../tools.js';
  import Chips from '../lib/Chips.svelte';

  let { close } = $props();
  const f = fasting();
  let hours = $state(S.me.fast_hours);
  const C = 2 * Math.PI * 52;
  const end = f && new Date((S.me.fast_start + S.me.fast_hours * 3600) * 1000);

  async function set(json) {
    try {
      await api('/me/settings', { method: 'PUT', json });
      await reloadMe();
      sfx(json.fast ? 'pop' : 'success');
      close();
    } catch {
      toast(t('saveFail'));
    }
  }
</script>

{#if f}
  <div class="form center">
    <h3>{t('fast.on', { h: S.me.fast_hours })}</h3>
    <div class="fast-big"><svg viewBox="0 0 120 120"><circle cx="60" cy="60" r="52" class="bg" /><circle cx="60" cy="60" r="52" class="fg" stroke-dasharray="{Math.min(1, f.done / f.goal) * C} {C}" /></svg></div>
    <b class="pen fast-time">{f.left ? hm(f.left) : t('fast.doneShort')}</b>
    <p class="hint">{f.left ? t('fast.until', { time: `${end.getHours()}:${String(end.getMinutes()).padStart(2, '0')}` }) : t('fast.done')}</p>
    <button class="pill" onclick={() => set({ fast: false })}>{t(f.left ? 'fast.stop' : 'fast.finish')}</button>
  </div>
{:else}
  <div class="form">
    <h3>{t('fast.title')}</h3>
    <p class="hint">{t('fast.hint')}</p>
    <Chips options={FASTS} bind:value={hours} label={(x) => `${x}:${24 - x}`} />
    <button class="pill" onclick={() => set({ fast: true, fast_hours: hours, tz: -new Date().getTimezoneOffset() })}>{t('fast.start')}</button>
  </div>
{/if}
