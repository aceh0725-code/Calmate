<!--
  CalJimi 好友-style screen: two linked cards (me / friend), the friend's meal
  list or our reactions, and a row of reaction buttons. With several friends,
  a row of name chips on top picks whose cards are shown.
-->
<script lang="ts">
  import { api } from '../api.ts';
  import { S, dayData, loadDay, curFriend, friendOf, pickFriend, me } from '../store.svelte.ts';
  import { openLazy } from '../sheet.svelte.ts';
  import { SHEETS } from '../lazy.ts';
  import { icon, kcalOf, nameOf, mealLabel, macro, REACTIONS, reactionOf, reactionLabel } from '../ui.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { sfx } from '../sound.ts';
  import NavBar from '../lib/NavBar.svelte';
  import WeekStrip from '../lib/WeekStrip.svelte';
  import Sticker from '../lib/Sticker.svelte';
  import Rx from '../lib/Rx.svelte';
  import type { Day } from '../types.ts';
  import type { ReactionKind } from '../ui.ts';

  const f = $derived(curFriend());
  const mine = $derived(dayData(me().id, S.day));
  const theirs = $derived(f && dayData(f.id, S.day));
  $effect(() => {
    if (!f) return;
    if (!mine) loadDay(me().id, S.day);
    if (!theirs) loadDay(f.id, S.day);
  });
  const meals = $derived(theirs?.meals || []);
  // Only what the two of us sent each other.
  const reacts = $derived(f ? [
    ...(theirs?.reactions || []).filter((r) => r.from === me().id).map((r) => ({ ...r, to: f })),
    ...(mine?.reactions || []).filter((r) => r.from === f.id).map((r) => ({ ...r, to: null })),
  ].sort((a, b) => b.at - a.at) : []);

  async function send(r: ReactionKind) {
    const f = curFriend();
    if (!f) return;
    try {
      await api('/reactions', { method: 'POST', json: { to: f.id, day: S.day, kind: r.kind } });
      sfx('cheer');
      toast(t('rx.sent', { name: f.nickname, label: reactionLabel(r.kind) }));
      S.ftab = 'reactions';
      await loadDay(f.id, S.day, true);
    } catch {
      sfx('oops');
      toast(t('rx.fail'));
    }
  }

  // Side by side under the cards: macros and exercise, each as a share of the pair.
  const sum = (d: Day | undefined, k: 'carb' | 'protein' | 'fat') => (d?.meals || []).reduce((a, m) => a + macro(m, k), 0);
  const versus = $derived([
    ...(['carb', 'protein', 'fat'] as const).map((k) => [t(k), sum(mine, k), sum(theirs, k), 'g'] as const),
    [t('st.exKcal'), Math.round(mine?.burned || 0), Math.round(theirs?.burned || 0), 'kcal'] as const,
  ]);

  const hhmm = (s: number) => { const at = new Date(s * 1000); return `${at.getHours()}:${String(at.getMinutes()).padStart(2, '0')}`; };
</script>

{#snippet addBtn()}
  <a class="ibtn" class:dot={me().incoming.length > 0} href="#/friends" aria-label={t('fr.add')}>{@html icon.userPlus}</a>
{/snippet}

{#snippet person(who: string, d: Day | undefined, goal: number, cls: string)}
  {@const kcal = Math.round(d?.total_kcal || 0)}
  <div class="pcard {cls}" class:over={kcal > goal}>
    <div class="avatar">{@html icon.user}</div>
    <b>{who}</b>
    <div class="pk"><span class="pen">{kcal}</span> / {goal} kcal</div>
    <div class="meter"><i style:width="{Math.min(100, (kcal / goal) * 100)}%"></i></div>
  </div>
{/snippet}

{#if !f}
  <main class="friend">
    <header class="top"><div class="logo">{t('together')}</div>{@render addBtn()}</header>
    <a class="empty pen" href="#/friends">{t('noFriend')}<small>{t('noFriendHint')}</small><span class="pill small">{t('fr.add')}</span></a>
    <NavBar active="friend" />
  </main>
{:else}
  <main class="friend">
    <header class="top">
      <div class="logo">{t('together')}</div>
      <div class="top-right"><button class="chip-btn" onclick={() => openLazy(SHEETS.goal)}>{t('setGoal')}</button>{@render addBtn()}</div>
    </header>
    {#if me().friends.length > 1}
      <div class="fpick">
        {#each me().friends as x (x.id)}<button class:on={x.id === f.id} onclick={() => pickFriend(x.id)}>{x.nickname}</button>{/each}
      </div>
    {/if}
    <WeekStrip day={S.day} today={S.today} onpick={(k) => (S.day = k)} />
    <section class="pair">
      {@render person(t('me'), mine, me().kcal_goal, 'me')}
      <div class="chain">{@html icon.link}</div>
      {@render person(f.nickname, theirs, f.kcal_goal, 'them')}
    </section>
    <div class="vs">
      {#each versus as [label, a, b, unit] (label)}
        <b class:win={a > b}>{a}<small>{unit}</small></b>
        <i><s class="me" style:width="{a + b ? (a / (a + b)) * 100 : 50}%"></s></i>
        <span>{label}</span>
        <i><s class="them" style:width="{a + b ? (b / (a + b)) * 100 : 50}%"></s></i>
        <b class:win={b > a}>{b}<small>{unit}</small></b>
      {/each}
    </div>
    <div class="tabs">
      <button class:on={S.ftab === 'meals'} onclick={() => (S.ftab = 'meals')}>{t('friendMeals', { name: f.nickname })}</button>
      <button class:on={S.ftab === 'reactions'} onclick={() => (S.ftab = 'reactions')}>{t('reactLog')}</button>
    </div>
    {#if S.ftab === 'meals'}
      {#if meals.length}
        <div class="list">
          {#each meals as m (m.id)}
            <a class="mrow" href="#/meal/{m.id}">
              <div class="thumb"><Sticker meal={m} /></div>
              <div class="mtext">
                <b class="pen">{nameOf(m) || mealLabel(m.meal_type)}</b>
                <small>{mealLabel(m.meal_type)} · {t('carb1')} {macro(m, 'carb')} · {t('protein1')} {macro(m, 'protein')} · {t('fat1')} {macro(m, 'fat')}</small>
              </div>
              <div class="mk">{m.items.length ? `${kcalOf(m)} kcal` : t('notEntered')}</div>
            </a>
          {/each}
        </div>
      {:else}
        <div class="empty pen">{t('noRecord')}<small>{t('noRecordHint')}</small></div>
      {/if}
    {:else if reacts.length}
      <div class="list">
        {#each reacts as r, i (i)}
          {@const from = r.from === me().id ? t('rx.fromMe') : t('rx.fromName', { name: friendOf(r.from)?.nickname || t('someone') })}
          {@const to = r.to ? t('rx.toName', { name: r.to.nickname }) : t('rx.toMe')}
          {@const rx = reactionOf(r.kind)}
          <div class="mrow">
            {#if rx}<Rx r={rx} />{/if}
            <div class="mtext"><b>{t('rx.line', { from, to, label: reactionLabel(r.kind) })}</b></div>
            <div class="mk">{hhmm(r.at)}</div>
          </div>
        {/each}
      </div>
    {:else}
      <div class="empty pen">{t('noReact')}<small>{t('noReactHint')}</small></div>
    {/if}
    <div class="react-bar">
      {#each REACTIONS.filter((r) => r.kind !== 'poke' || !meals.length) as r (r.kind)}
        <button class="react" onclick={() => send(r)}><Rx {r} /><small>{reactionLabel(r.kind)}</small></button>
      {/each}
    </div>
    <a class="add-for" href="#/capture/{f.id}">{t('recordFor', { name: f.nickname })}</a>
    <NavBar active="friend" />
  </main>
{/if}

<style>
  .pair { position: relative; display: grid; grid-template-columns: 1fr 1fr; gap: 18px; margin: 4px 0 18px; }
  .pcard { border-radius: 24px; padding: 14px; box-shadow: var(--shadow); display: flex; flex-direction: column; align-items: center; gap: 2px; border: 3px solid #fff; }
  .pcard.me { background: var(--yellow-soft); transform: rotate(-3deg); }
  .pcard.them { background: #d9f3bd; transform: rotate(3deg); }
  .pcard .avatar { width: 52px; height: 52px; border-radius: 50%; background: #fff; display: grid; place-items: center; color: var(--brown); }
  .pcard :global(b) { margin-top: 4px; }
  .pk { font-size: 12px; color: #8a7f75; }
  .pk :global(span) { font-size: 26px; color: var(--ink); }
  .pcard.over .pk :global(span) { color: var(--red); }
  .meter { width: 100%; height: 6px; border-radius: 3px; background: rgba(255,255,255,.7); overflow: hidden; margin-top: 6px; }
  .meter :global(i) { display: block; height: 100%; background: var(--green); border-radius: 3px; }
  .pcard.over .meter :global(i) { background: var(--red); }
  .chain { position: absolute; left: 50%; top: 42%; transform: translate(-50%, -50%) rotate(-30deg); width: 40px; height: 40px; border-radius: 50%; background: #fff; display: grid; place-items: center; color: #9aa; box-shadow: var(--shadow); z-index: 1; }
  .tabs { display: flex; gap: 18px; border-bottom: 1px solid var(--line); margin-bottom: 10px; }
  .tabs :global(button) { padding: 8px 2px; color: var(--gray); font-weight: 600; }
  .tabs button.on { color: var(--ink); box-shadow: inset 0 -3px 0 var(--green); }
  .mrow { display: flex; align-items: center; gap: 12px; background: var(--card); border-radius: 18px; padding: 10px 14px; box-shadow: 0 2px 8px rgba(80,60,40,.06); }
  .thumb { width: 56px; height: 56px; display: grid; place-items: center; flex: none; }
  .mtext { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .mtext :global(b) { font-size: 20px; font-weight: 400; color: var(--brown); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mtext :global(small) { color: var(--gray); font-size: 12px; }
  .mk { color: var(--gray); font-size: 13px; white-space: nowrap; }
  .react-bar { display: grid; grid-template-columns: repeat(6, 1fr); gap: 4px; margin: 18px 0 8px; }
  .react { display: flex; flex-direction: column; align-items: center; gap: 4px; }
  .react :global(small) { font-size: 11px; color: #7d736a; white-space: nowrap; }
  .react:active .rx { transform: scale(.9) rotate(-8deg); }
  .add-for { display: block; text-align: center; color: #3c7a1d; font-size: 14px; padding: 8px; }
  .pill.small { font-family: -apple-system, sans-serif; font-size: 14px; padding: 10px 20px; margin-top: 12px; }
  .fpick { display: flex; gap: 6px; overflow-x: auto; padding: 2px 0 6px; scrollbar-width: none; }
  .fpick :global(button) { flex: none; padding: 6px 14px; border-radius: 999px; background: #fff; box-shadow: inset 0 0 0 1.5px var(--line); color: #8a7f75; font-weight: 600; font-size: 13px; }
  .fpick button.on { background: var(--green); color: #fff; box-shadow: none; }
  .vs { display: grid; grid-template-columns: 54px 1fr auto 1fr 54px; align-items: center; gap: 6px 6px; margin: 4px 16px 12px; font-size: 12px; }
  .vs :global(b) { font-weight: 600; color: var(--gray); }
  .vs :global(b:last-child), .vs :global(b:nth-child(5n)) { text-align: right; }
  .vs :global(b.win) { color: var(--brown); }
  .vs :global(small) { font-weight: 400; font-size: 10px; margin-left: 1px; }
  .vs :global(span) { color: var(--gray); text-align: center; min-width: 40px; }
  .vs :global(i) { height: 6px; border-radius: 3px; background: #efe9e2; overflow: hidden; display: flex; }
  .vs :global(i:nth-child(5n+2)) { justify-content: flex-end; }
  .vs :global(s.me) { background: #ffc56b; border-radius: 3px; }
  .vs :global(s.them) { background: #9ed873; border-radius: 3px; }
</style>
