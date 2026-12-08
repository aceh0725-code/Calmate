<!--
  CalJimi 好友-style screen: two linked cards (me / friend), the friend's meal
  list or our reactions, and a row of reaction buttons. With several friends,
  a row of name chips on top picks whose cards are shown.
-->
<script lang="ts">
  import { api } from '../api.ts';
  import { S, dayData, loadDay, curFriend, friendOf, pickFriend, me } from '../store.svelte.ts';
  import { openSheet } from '../sheet.svelte.ts';
  import { icon, kcalOf, nameOf, mealLabel, macro, REACTIONS, reactionOf, reactionLabel } from '../ui.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { sfx } from '../sound.ts';
  import NavBar from '../lib/NavBar.svelte';
  import WeekStrip from '../lib/WeekStrip.svelte';
  import Sticker from '../lib/Sticker.svelte';
  import Rx from '../lib/Rx.svelte';
  import GoalSheet from '../sheets/Goal.svelte';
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
      <div class="top-right"><button class="chip-btn" onclick={() => openSheet(GoalSheet)}>{t('setGoal')}</button>{@render addBtn()}</div>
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
