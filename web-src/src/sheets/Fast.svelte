<script lang="ts">
  import { api } from '../api.ts';
  import { reloadMe, me } from '../store.svelte.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { sfx } from '../sound.ts';
  import { fasting, hm, FASTS } from '../tools.ts';
  import Chips from '../lib/Chips.svelte';
  import type { SheetProps } from '../sheet.svelte.ts';

  let { close }: SheetProps = $props();
  const f = fasting();
  let hours = $state(me().fast_hours);
  const C = 2 * Math.PI * 52;
  const end = f ? new Date((me().fast_start! + me().fast_hours * 3600) * 1000) : null;

  async function set(json: { fast: boolean; fast_hours?: number; tz?: number }) {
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

{#if f && end}
  <div class="form center">
    <h3>{t('fast.on', { h: me().fast_hours })}</h3>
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

<style>
  .form.center { align-items: center; text-align: center; }
  .fast-big :global(svg) { width: 160px; height: 160px; transform: rotate(-90deg); }
  .fast-big :global(circle) { fill: none; stroke-width: 10; stroke-linecap: round; }
  .fast-big .bg { stroke: #f3ece5; }
   .fast-big .fg { stroke: #ef7d6b; animation: ringIn 1s ease-out both; }
  .fast-time { font-size: 40px; color: var(--brown); margin-top: -104px; margin-bottom: 52px; }
</style>
