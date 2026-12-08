<!--
  nosh-style home: week strip, spiral notebook card with today's total,
  two-column sticker grid with handwritten names, + pill at the bottom.
-->
<script>
  import { api } from '../api.js';
  import { S, dayData, loadDay, rows } from '../store.svelte.js';
  import { openSheet } from '../sheet.svelte.js';
  import { sfx } from '../sound.js';
  import { budget, fasting, hm } from '../tools.js';
  import { icon, kcalOf, nameOf, mealLabel, macro, toast, parseDay, addDays, fmtDay } from '../ui.js';
  import { t } from '../i18n.svelte.js';
  import { hold } from '../lib/hold.js';
  import NavBar from '../lib/NavBar.svelte';
  import WeekStrip from '../lib/WeekStrip.svelte';
  import Roll from '../lib/Roll.svelte';
  import Sticker from '../lib/Sticker.svelte';
  import GoalSheet from '../sheets/Goal.svelte';
  import MenuSheet from '../sheets/Menu.svelte';
  import WeightSheet from '../sheets/Weight.svelte';
  import ExerciseSheet from '../sheets/Exercise.svelte';
  import CanEatSheet from '../sheets/CanEat.svelte';
  import CompareSheet from '../sheets/Compare.svelte';
  import FastSheet from '../sheets/Fast.svelte';

  const uid = $derived(S.me.id);
  const d = $derived(dayData(uid, S.day));
  $effect(() => { if (!d) loadDay(uid, S.day); });
  const local = $derived(S.local.filter((m) => m.day === S.day && (m.owner || uid) === uid));
  const meals = $derived(d?.meals || []);
  const total = $derived(Math.round((d?.total_kcal || 0) + local.reduce((a, m) => a + kcalOf(m), 0)));
  const goal = $derived(S.me.kcal_goal);

  /** Share of the goal per day of the shown week: the loaded day if we have it, else the history totals. */
  const ratio = $derived.by(() => {
    const day = parseDay(S.day);
    const mon = addDays(day, -((day.getDay() + 6) % 7));
    const week = rows(fmtDay(mon), fmtDay(addDays(mon, 6)));
    return (k) => (dayData(uid, k)?.total_kcal ?? week?.get(k)?.kcal ?? 0) / goal;
  });

  // The fasting countdown on the tool button moves every 30 s.
  let now = $state(Date.now());
  const fast = $derived(fasting(now));
  $effect(() => {
    if (!fast?.left) return;
    const id = setInterval(() => (now = Date.now()), 30e3);
    return () => clearInterval(id);
  });
  const plan = $derived(d && budget(d));

  const CUP = 250; // ml per cup
  /** Daily water goal: about 33 ml per kg of the latest weight (CalJimi does the same), else 2 L. */
  const waterGoal = (d) => Math.min(3500, Math.max(1500, Math.round(((d.weight || d.last_weight || 0) * 33 || 2000) / CUP) * CUP));
  const cups = $derived(d ? Math.round((d.water_ml || 0) / CUP) : 0);

  async function putBody(json) {
    const day = d;
    const old = { water_ml: day.water_ml, weight: day.weight };
    Object.assign(day, json.weight === 0 ? { ...json, weight: null } : json);
    try {
      Object.assign(day, await api(`/body/${day.day}`, { method: 'PUT', json }));
    } catch {
      Object.assign(day, old);
      toast(t('saveFail'));
    }
  }

  async function weightSheet() {
    const r = await openSheet(WeightSheet, { weight: d.weight });
    if (r) putBody({ weight: r.weight });
  }

  // Long press: the page blurs, the sticker lifts, copy and delete float beside it.
  let held = $state(null); // { m, r: DOMRect }
  let sure = $state(false);
  let leaving = $state(false);
  function lift(m, node) {
    held = { m, r: node.getBoundingClientRect() };
    sure = false;
    leaving = false;
  }
  function drop() {
    leaving = true;
    setTimeout(() => (held = null), 200);
  }
  const reload = () => loadDay(S.me.id, S.day, true);
  async function copy() {
    const m = held.m;
    drop();
    try { await api(`/meals/${m.id}/copy`, { method: 'POST' }); sfx('stick'); await reload(); } catch { sfx('oops'); toast(t('saveFail')); }
  }
  // Delete asks once more on the same button: tap again to really delete.
  async function del() {
    if (!sure) { sure = true; toast(t('delAgain')); return; }
    const m = held.m;
    drop();
    try { await api(`/meals/${m.id}`, { method: 'DELETE' }); sfx('trash'); await reload(); } catch { sfx('oops'); toast(t('saveFail')); }
  }

  const TOOL_ICONS = {
    ex: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="14" cy="4.5" r="1.8"/><path d="M8 21l3-6 3 2v5M6 11l3-3h4l2 3 3 1M11 15l-1-4"/></svg>',
    can: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><path d="M9.5 9.5a2.5 2.5 0 114 2c-1 .7-1.5 1.2-1.5 2.3M12 17v.2"/></svg>',
    cmp: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v16M5 20h14M5 8l-2.5 6h5zM19 8l-2.5 6h5zM5 8h14"/></svg>',
    fast: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="13" r="7.5"/><path d="M12 9v4l2.5 2M10 2.5h4"/></svg>',
  };

  // Own drawings for the empty day: a smiling rice bowl, and a hand-drawn arrow to the + button.
  const BOWL = `<svg viewBox="0 0 120 100" fill="none" stroke="#d9cfc4" stroke-width="3" stroke-linecap="round" stroke-linejoin="round">
  <path d="M42 22c-4-6 4-9 0-15M60 20c-4-6 4-9 0-15M78 22c-4-6 4-9 0-15" stroke-width="2.5"/>
  <path d="M22 44c0-9 17-14 38-14s38 5 38 14"/><path d="M18 46h84c0 24-18 40-42 40S18 70 18 46z" fill="#fffdf9"/>
  <path d="M46 88h28"/><circle cx="48" cy="60" r="2.4" fill="#d9cfc4"/><circle cx="72" cy="60" r="2.4" fill="#d9cfc4"/>
  <path d="M54 67c3 3 9 3 12 0"/><path d="M38 66h4M78 66h4" stroke="#f3c6bd"/></svg>`;
  const ARROW = `<svg viewBox="0 0 60 120" fill="none" stroke="#d9cfc4" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
  <path d="M18 4c22 18 26 40 10 60-10 13-8 32 6 50" stroke-dasharray="1 7"/><path d="M24 104l10 10 6-14"/></svg>`;
</script>

{#snippet cardBody(m)}
  <div class="pic"><Sticker meal={m} />{#if m.note}<div class="memo pen">{m.note}</div>{/if}</div>
  <div class="name pen" class:dim={!nameOf(m)}>{nameOf(m) || mealLabel(m.meal_type)}</div>
  <div class="kcal">{m.items.length ? `${kcalOf(m)} kcal` : t('notEntered')}</div>
{/snippet}

{#snippet tool(cls, label, onclick, on = false)}
  <button class="tool {cls}" class:on {onclick}><i>{@html TOOL_ICONS[cls]}</i><span>{label}</span></button>
{/snippet}

<main class="home">
  <header class="top">
    <div class="logo">calmate</div>
    <div class="top-right">
      <a class="ibtn" href="#/history" aria-label={t('hist.title')}>{@html icon.calendar}</a>
      <button class="ibtn" aria-label={t('menu')} onclick={() => openSheet(MenuSheet)}>{@html icon.user}</button>
    </div>
  </header>
  <WeekStrip day={S.day} today={S.today} onpick={(k) => (S.day = k)} {ratio} />
  <section class="book">
    <button class="book-label" onclick={() => openSheet(GoalSheet)}>{t('kcalLabel')}<i>{@html icon.chevron}</i></button>
    <div class="book-total pen" class:over={total > goal}><b><Roll key="home" value={total} /></b><span>/{goal}</span></div>
    <div class="book-macros">
      {#each ['carb', 'protein', 'fat'] as k (k)}
        <span>{t(k)} <b>{meals.reduce((a, m) => a + macro(m, k), 0)}</b>g</span>
      {/each}
    </div>
    {#if meals.length || local.length}
      <div class="grid">
        {#each local as m (m.id)}
          <!-- Just saved: the sticker flies down onto the board. -->
          <div class="card local" class:fly={Date.now() - m.at < 1500}>
            <div class="pic">
              {#if m.stickerUrl}<img class="st" src={m.stickerUrl} alt="" />{:else}<div class="ph"><img src={m.photoUrl} alt="" /></div>{/if}
            </div>
            <div class="name pen">{nameOf(m) || mealLabel(m.meal_type)}</div>
            <div class="kcal">{t('uploading')}</div>
          </div>
        {/each}
        {#each meals as m (m.id)}
          <a class="card" href="#/meal/{m.id}" use:hold={(node) => lift(m, node)}>{@render cardBody(m)}</a>
        {/each}
      </div>
    {:else}
      <div class="empty pen">
        <div class="empty-art">{@html BOWL}</div>{t('empty')}<small>{t('emptyHint')}</small>
        <div class="empty-arrow">{@html ARROW}</div>
      </div>
    {/if}
  </section>

  {#if d}
    <!-- CalJimi-style: a half-ring gauge of what is left (goal − eaten + burned) and the helpers. -->
    <section class="plan">
      <div class="gauge">
        <div><svg viewBox="0 0 120 66"><path d="M10 60a50 50 0 01100 0" class="bg" /><path d="M10 60a50 50 0 01100 0" pathLength="100" class="fg" class:over={plan.left < 0} stroke-dasharray="{Math.min(1, plan.eaten / (goal + plan.burned)) * 100} 101" /></svg></div>
        <div class="gauge-mid"><small>{t(plan.left < 0 ? 'plan.over' : 'plan.left')}</small><b class="pen"><Roll key="left" value={Math.abs(plan.left)} /></b><small>kcal</small></div>
        <div class="gauge-side"><span>{t('plan.eaten')}<b>{plan.eaten}</b></span><span>{t('plan.burned')}<b>{plan.burned}</b></span></div>
      </div>
      <div class="tools">
        {@render tool('ex', t('plan.ex'), () => openSheet(ExerciseSheet))}
        {@render tool('can', t('plan.can'), () => openSheet(CanEatSheet))}
        {@render tool('cmp', t('plan.cmp'), () => openSheet(CompareSheet))}
        {@render tool('fast', fast ? (fast.left ? hm(fast.left) : t('fast.doneShort')) : t('plan.fast'), () => openSheet(FastSheet), !!fast)}
      </div>
    </section>

    <!-- Water cups (tap to fill up to that cup, tap the last full one to empty it) and weight. -->
    <section class="body-log">
      <div class="water">
        <span>{t('water')}</span>
        <div class="cups">
          {#each Array(waterGoal(d) / CUP) as _, i (i)}
            <button class="cup" class:on={i < cups} aria-label="{(i + 1) * CUP}ml" onclick={() => putBody({ water_ml: (i + 1 === cups ? i : i + 1) * CUP })}>{@html icon.cup}</button>
          {/each}
        </div>
        <small>{d.water_ml || 0}/{waterGoal(d)}ml</small>
      </div>
      <button class="weight" onclick={weightSheet}>
        {#if d.weight}<span>{t('weight')} <b class="pen">{d.weight}</b>kg</span>{:else}{t('weight.add')}{/if}
      </button>
    </section>
  {/if}
  <NavBar active="mine" />
</main>

{#if held}
  {@const r = held.r}
  {@const right = r.left + r.width / 2 < innerWidth / 2}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="hold" class:out={leaving} onclick={(e) => e.target === e.currentTarget && drop()}>
    <div class="card held" style="left:{r.left}px;top:{r.top}px;width:{r.width}px">{@render cardBody(held.m)}</div>
    <div class="hold-acts" style="top:{r.top + 8}px;{right ? `left:${r.right - 4}px` : `right:${innerWidth - r.left - 4}px`}">
      <button class="hold-btn" aria-label={t('copy')} onclick={copy}>{@html icon.copy}</button>
      <button class="hold-btn" class:sure title={sure ? t('delAgain') : undefined} aria-label={t('delete')} onclick={del}>{@html icon.trash}</button>
    </div>
  </div>
{/if}
