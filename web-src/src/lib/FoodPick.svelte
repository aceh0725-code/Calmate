<!--
  Food name suggestions from the nutrition DB: type a name, pick a row, and
  kcal and macros for one serving fill in. `onpick(food)` also gets null when
  the name is typed over, so a stale pick is dropped.
-->
<script lang="ts">
  import { api } from '../api.ts';
  import type { Food } from '../types.ts';

  interface Props { value?: string; placeholder?: string; cls?: string; maxlength?: number; onpick: (f: Food | null) => void }
  let { value = $bindable(''), placeholder = '', cls = '', maxlength, onpick }: Props = $props();
  let foods = $state<Food[]>([]);
  let open = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined, seq = 0;

  function input() {
    onpick(null);
    clearTimeout(timer);
    const q = value.trim();
    if (!q) return (open = false);
    timer = setTimeout(async () => {
      const n = ++seq;
      const r = await api<Food[]>('/foods?q=' + encodeURIComponent(q)).catch((): Food[] => []);
      if (n !== seq) return;
      foods = r;
      open = r.length > 0;
    }, 150);
  }

  // pointerdown, not click: it lands before the input's blur hides the list.
  function pick(e: Event, f: Food) {
    e.preventDefault();
    value = f.name;
    open = false;
    onpick(f);
  }
</script>

<div class="fpickw">
  <input class={cls} {placeholder} {maxlength} autocomplete="off" bind:value oninput={input} onblur={() => (open = false)} />
  <ul class="fsug" hidden={!open}>
    {#each foods as f (f.id)}
      <li onpointerdown={(e) => pick(e, f)}>
        <span>{f.name}{#if f.maker}<small>{f.maker}</small>{/if}</span><b>{f.kcal} kcal · {f.amount}{f.unit}</b>
      </li>
    {/each}
  </ul>
</div>

<style>
  /* Food name suggestions (nutrition DB) */
  .fpickw { position: relative; }
  .fpickw > :global(input) { width: 100%; }
  .fsug { position: absolute; left: 0; right: 0; top: calc(100% + 4px); z-index: 30; margin: 0; padding: 4px 0; list-style: none; background: var(--card); border-radius: 14px; box-shadow: var(--shadow); max-height: 42dvh; overflow-y: auto; }
  .fsug :global(li) { display: flex; justify-content: space-between; gap: 10px; padding: 10px 14px; cursor: pointer; }
  .fsug :global(li) + :global(li) { border-top: 1px solid var(--line); }
  .fsug :global(li:active) { background: var(--green-soft); }
  .fsug :global(span) { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fsug :global(small) { margin-left: 6px; color: var(--gray); }
  .fsug :global(b) { flex: none; font-weight: 500; color: var(--brown); font-size: .9em; }
</style>
