<!--
  nosh-style capture: live camera inside a dashed frame, shutter / album.
  The phone cuts the sticker out itself (client → laptop → NAS order); if it
  can't, the photo goes up alone and the server cuts it out.
-->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import * as outbox from '../outbox.ts';
  import { S, refreshLocal, sync, friendOf, go } from '../store.svelte.ts';
  import { icon, MEAL_KINDS, mealLabel, mealTypeNow, dayOf, wanted } from '../ui.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { decodePhoto, takenAt } from '../photo.ts';
  import { sfx } from '../sound.ts';
  import Chips from '../lib/Chips.svelte';
  import FoodPick from '../lib/FoodPick.svelte';
  import { crops, guess, SURE, type Guess } from '../dish.ts';
  import type { Food, Item, MealType } from '../types.ts';

  let { forFriend }: { forFriend: number } = $props(); // friend's user id, 0 for my own diary

  let video = $state<HTMLVideoElement>();
  let fileInput = $state<HTMLInputElement>();
  let stream: MediaStream | null = null;
  let nocam = $state(false);
  let gen = 0; // bumps on every (re)start so a late camera stream is dropped

  function stopCamera() {
    stream?.getTracks().forEach((x) => x.stop());
    stream = null;
  }

  function startCamera() {
    const my = ++gen;
    nocam = false;
    navigator.mediaDevices?.getUserMedia({ video: { facingMode: 'environment', width: { ideal: 1920 }, height: { ideal: 1440 } }, audio: false })
      .then((s) => {
        if (my !== gen || shot) return s.getTracks().forEach((x) => x.stop());
        stream = s;
        if (video) video.srcObject = s;
      })
      .catch(() => { if (my === gen) nocam = true; });
  }

  $effect(() => { if (video && !shot) startCamera(); });
  onDestroy(() => {
    gen++; stopCamera(); clearInterval(ticker);
    if (shot) URL.revokeObjectURL(shot.photoUrl);
    if (stickerUrl) URL.revokeObjectURL(stickerUrl);
  });

  const close = () => (history.length > 1 ? history.back() : go('#/'));

  /** Long side ≤ 1024px JPEG (about 150KB) plus the bitmap for the cutout. */
  async function shrink(source: CanvasImageSource, w: number, hgt: number) {
    const k = Math.min(1, 1024 / Math.max(w, hgt));
    const c = document.createElement('canvas');
    c.width = Math.round(w * k);
    c.height = Math.round(hgt * k);
    c.getContext('2d')!.drawImage(source, 0, 0, c.width, c.height);
    const blob = await new Promise<Blob>((ok, no) => c.toBlob((b) => (b ? ok(b) : no(new Error('encode failed'))), 'image/jpeg', 0.85));
    const bitmap = await createImageBitmap(c);
    c.width = c.height = 0; // frees the canvas memory now, not at the next GC
    return { blob, bitmap };
  }

  async function shoot() {
    if (!video?.videoWidth) return toast(t('cap.notReady'));
    sfx('shutter');
    review(await shrink(video, video.videoWidth, video.videoHeight));
  }

  async function fromFile() {
    const f = fileInput?.files?.[0];
    if (!f) return;
    try {
      const [bm, taken] = await Promise.all([decodePhoto(f), takenAt(f)]);
      // The full-size decode (12 MP ≈ 48 MB) goes as soon as the 1024px copy exists.
      const small = await shrink(bm, bm.width, bm.height).finally(() => bm.close());
      review({ ...small, taken });
    } catch {
      sfx('oops');
      toast(t('cap.badPhoto'));
    }
  }

  // Review: the photo, the cutout's progress, then the meal form like nosh's quick note.
  let shot = $state<{ blob: Blob; photoUrl: string } | null>(null);
  let stickerUrl = $state<string | null>(null);
  let sticker: Blob | null = null;
  let ready = $state(false);
  let saving = $state(false);
  let step = $state('cap.cutting');
  let failed = $state(false);
  let ticker: ReturnType<typeof setInterval> | undefined;
  let type = $state<MealType>('snack');
  let day = $state('');
  let name = $state(''), kcal = $state<number | null>(null), note = $state('');
  let food = $state.raw<Food | null>(null); // picked from the nutrition DB
  // On-device dish guesses (top 5); `aiName` is the label of the one picked, for learning.
  let guesses = $state<Guess[]>([]);
  let aiName: string | null = null;
  let aiMsg = $state('');
  // The top guess filled in by itself (nosh-style); any tap or edit makes it the user's own.
  let auto = false;
  // How much of one DB serving was eaten: the photo can't tell, so it's one tap.
  const PORTIONS = [0.5, 1, 1.5, 2];
  let portion = $state(1);

  async function review({ blob, bitmap, taken = null }: { blob: Blob; bitmap: ImageBitmap; taken?: Date | null }) {
    gen++;
    stopCamera();
    shot = { blob, photoUrl: URL.createObjectURL(blob) };
    // An album photo goes to the day and meal it was taken at (EXIF), a new shot to now.
    type = wanted.type ?? mealTypeNow(taken || new Date());
    wanted.type = null;
    day = taken ? dayOf(taken) : (S.day > S.today ? S.today : S.day);
    // The status pill cycles while the phone works, like a little progress story.
    const steps = ['cap.cutting', 'cap.shaping', 'cap.almost'];
    let i = 0;
    ticker = setInterval(() => { if (i < steps.length - 1) step = steps[++i]; }, 1600);
    const mine = shot;
    const x = crops(bitmap); // taken now: the bitmap is closed after the cutout
    try {
      const { makeSticker } = await import('../cutout.ts'); // ~15MB WASM, loaded only here
      const work = makeSticker(bitmap).finally(() => bitmap.close());
      work.catch(() => {}); // after a timeout nobody waits for it any more
      const r = await Promise.race([work, new Promise<never>((_, rej) => setTimeout(() => rej(new Error('timeout')), 25000))]);
      if (!r) throw new Error('no food found');
      if (shot !== mine) return;
      sticker = r.blob;
      sfx('pop');
      stickerUrl = URL.createObjectURL(r.blob);
    } catch (e) {
      if (shot !== mine) return;
      console.warn('on-device cutout failed, the server will do it', e);
      failed = true;
    }
    bitmap.close(); // also when the cutout module failed to load (closing twice is fine)
    clearInterval(ticker);
    ready = true;
    // After the cutout, not alongside it: two models at once is a lot for a phone.
    if (shot === mine) recognise(x, mine);
  }

  async function recognise(x: Float32Array, mine: typeof shot) {
    aiMsg = t('cap.aiThinking');
    try {
      const g = await guess(x, (pct) => { if (shot === mine) aiMsg = t('cap.aiLoading', { p: pct }); });
      if (shot !== mine) return;
      guesses = g;
      if (!name.trim() && g[0]?.p >= SURE) {
        pickGuess(g[0]);
        auto = true;
      }
    } catch (e) {
      console.warn('on-device dish recognition failed, the NAS or laptop will do it', e);
    }
    if (shot === mine) aiMsg = ''; // (also after a failure)
  }

  function pickGuess(g: Guess) {
    name = g.food.name;
    food = g.food;
    aiName = g.zh;
    auto = false;
    setPortion(1);
  }

  function setPortion(p: number) {
    portion = p;
    auto = false;
    if (food) kcal = Math.round(food.kcal * p);
  }

  function retake() {
    clearInterval(ticker);
    if (shot) URL.revokeObjectURL(shot.photoUrl);
    if (stickerUrl) URL.revokeObjectURL(stickerUrl);
    shot = null;
    stickerUrl = null;
    sticker = null;
    ready = failed = false;
    step = 'cap.cutting';
    name = note = aiMsg = '';
    kcal = null;
    food = null;
    guesses = [];
    aiName = null;
    auto = false;
    portion = 1;
  }

  /** The typed food as one item; a DB pick brings its nutrients, scaled to the kcal typed. */
  function item(label: string): Item {
    const kc = +(kcal ?? 0) || 0;
    if (!food) return { label, kcal: kc, grams: 0, food_id: null, carb: null, protein: null, fat: null, fiber: null, sugar: null, sodium: null };
    // A changed kcal means a bigger or smaller portion: scale the rest with it.
    const k = food.kcal ? kc / food.kcal : 1;
    const of = (v: number | null) => (v == null ? null : Math.round(v * k * 10) / 10);
    return { label, kcal: kc, food_id: food.id, grams: of(food.amount) ?? 0, carb: of(food.carb), protein: of(food.protein), fat: of(food.fat),
      fiber: of(food.fiber), sugar: of(food.sugar), sodium: of(food.sodium), ai_name: aiName };
  }

  async function save() {
    if (!shot) return;
    saving = true;
    sfx('stick');
    const items = name.trim() ? [item(name.trim())] : [];
    await outbox.add({ day, meal_type: type, owner: forFriend || undefined, photo: shot.blob, sticker, items, note: note.trim(), guess: auto });
    go(forFriend ? '#/friend' : '#/');
    await refreshLocal();
    sync();
  }

  const sparks = [[8, 18, 0.55], [86, 10, 0.7], [90, 78, 0.85]];
</script>

<main class="capture">
  <div class="cap-top">{forFriend ? t('cap.forFriend', { name: friendOf(forFriend)?.nickname ?? '' }) : t('cap.title')}</div>
  <div class="stage">
    {#if !shot}
      <!-- svelte-ignore a11y_media_has_caption -->
      <video playsinline muted autoplay bind:this={video}></video>
      <div class="frame"></div>
      {#if nocam}<p class="nocam pen">{t('cap.nocam')}<br />{t('cap.nocamHint')}</p>{/if}
    {:else if stickerUrl}
      <img class="shot shrink" src={shot.photoUrl} alt="" />
      <!-- The finished sticker: springs in tilted, a dashed outline draws itself around it, sparkles pop. -->
      <div class="st-reveal">
        <div class="st-tilt">
          <img src={stickerUrl} alt="" />
          <div><svg class="st-ring" viewBox="0 0 100 100" preserveAspectRatio="none"><rect x="3" y="3" width="94" height="94" rx="22" pathLength="100" /></svg></div>
        </div>
        {#each sparks as [x, y, d]}<i class="spark" style="left:{x}%;top:{y}%;animation-delay:{d}s">{@html icon.sparkle}</i>{/each}
      </div>
    {:else}
      <img class="shot" src={shot.photoUrl} alt="" />
      <div class="frame" class:cutting={!failed}></div>
      <div class="cut-msg"><i>{@html icon.sparkle}</i><span>{failed ? t('cap.server') : t(step)}</span></div>
    {/if}
  </div>
  {#if !shot}
    <div class="cap-bar">
      <button class="ibtn" aria-label={t('close')} onclick={close}>{@html icon.close}</button>
      <button class="shutter" aria-label={t('shoot')} onclick={shoot}></button>
      <button class="ibtn" aria-label={t('album')} onclick={() => fileInput?.click()}>{@html icon.album}</button>
      <input type="file" accept="image/*,.heic,.heif,.avif" hidden bind:this={fileInput} onchange={fromFile} />
    </div>
  {:else}
    <div class="cap-form">
      {#if day !== S.day}<div class="cap-day">{t('cap.takenOn', { m: +day.slice(5, 7), d: +day.slice(8) })}</div>{/if}
      {#if guesses.length}
        <div class="guess"><span>{t('cap.ai')}</span>{#each guesses as g (g.zh)}<button type="button" class:on={food?.id === g.food.id} onclick={() => pickGuess(g)}>{g.food.name}</button>{/each}</div>
      {:else if aiMsg}<div class="guess"><span>{aiMsg}</span></div>{/if}
      <Chips options={MEAL_KINDS} bind:value={type} label={mealLabel} />
      <FoodPick bind:value={name} placeholder={t('cap.name')} maxlength={60} onpick={(f) => { food = f; aiName = null; auto = false; portion = 1; if (f) kcal = f.kcal; }} />
      {#if food}
        <div class="chips portion">
          {#each PORTIONS as p (p)}<button type="button" class:on={p === portion} onclick={() => setPortion(p)}>{t(`cap.p${p * 10}`, { g: Math.round(food.amount * p), u: food.unit })}</button>{/each}
        </div>
      {/if}
      <input placeholder="kcal" type="number" inputmode="numeric" min="0" bind:value={kcal} oninput={() => (auto = false)} />
      <textarea placeholder={t('cap.note')} rows="2" maxlength="120" bind:value={note}></textarea>
      <div class="cap-actions">
        <button class="ghost" onclick={retake}>{t('cap.retake')}</button>
        <button class="pill" disabled={!ready || saving} onclick={save}>{ready ? t('cap.stick') : t('cap.cuttingBtn')}</button>
      </div>
    </div>
  {/if}
</main>

<style>
  .cap-top { text-align: center; color: var(--gray); font-size: 13px; padding: 10px 0; }
  .stage { position: relative; aspect-ratio: 3 / 4; border-radius: 28px; overflow: hidden; background: #e9e5df; }
  .stage :global(video), .stage .shot { width: 100%; height: 100%; object-fit: cover; display: block; }
  .frame { position: absolute; inset: 13%; border: 3px dashed rgba(255,255,255,.9); border-radius: 30px; }
  .frame.cutting { animation: breathe 1.1s ease-in-out infinite; }
  .cut-msg { position: absolute; left: 50%; top: 16px; transform: translateX(-50%); display: flex; align-items: center; gap: 6px; white-space: nowrap;
    background: rgba(255,255,255,.92); color: var(--brown); font-size: 13px; padding: 6px 14px 6px 10px; border-radius: 999px; box-shadow: var(--shadow); }
  .cut-msg :global(i) :global(svg) { width: 15px; height: 15px; color: #ffb13d; fill: #ffd84d; animation: twinkle 1.2s ease-in-out infinite; }
  .cut-msg :global(span) { animation: fadeUp .35s ease both; }
  .shot.shrink { animation: shrinkAway .55s cubic-bezier(.5,0,.7,.4) forwards; }
  .st-reveal { position: absolute; inset: 0; display: grid; place-items: center; }
  .st-tilt { position: relative; width: 74%; height: 74%; display: grid; place-items: center; animation: stickIn .7s .25s cubic-bezier(.2,1.5,.4,1) both; }
  .st-tilt :global(img) { max-width: 100%; max-height: 100%; filter: drop-shadow(0 10px 16px rgba(0,0,0,.22)); }
  .st-tilt > :global(div) { position: absolute; inset: -6%; }
  .st-ring { width: 100%; height: 100%; overflow: visible; }
  .st-ring :global(rect) { fill: none; stroke: #fff; vector-effect: non-scaling-stroke; stroke-width: 3;
    filter: drop-shadow(0 1px 2px rgba(0,0,0,.18)); animation: drawRing 1s .7s ease-out both, march 6s 1.7s linear infinite; }
  .spark { position: absolute; width: 20px; height: 20px; color: #ffc93d; animation: sparkPop .6s cubic-bezier(.2,1.6,.4,1) both, twinkle 1.6s 1s ease-in-out infinite; }
  .spark :global(svg) { width: 100%; height: 100%; fill: #ffe27a; }
  .guess { display: flex; gap: 6px; overflow-x: auto; align-items: center; scrollbar-width: none; }
  .guess span { flex: none; font-size: 12px; font-weight: 700; color: #ffb13d; }
  .guess button { flex: none; padding: 7px 12px; border-radius: 999px; background: #fff8e6; box-shadow: inset 0 0 0 1.5px #ffd84d; color: var(--brown); font-size: 13px; font-weight: 600; }
  .guess button.on { background: var(--ink); color: #fff; box-shadow: none; }
  .portion button { padding: 6px 0; font-size: 13px; line-height: 1.25; white-space: pre-line; }
  .cap-form > :global(*) { animation: fadeUp .4s ease both; }
  .cap-form > :global(:nth-child(2)) { animation-delay: .06s; }
   .cap-form > :global(:nth-child(3)) { animation-delay: .12s; }
  .cap-form > :global(:nth-child(4)) { animation-delay: .18s; }
   .cap-form > :global(:nth-child(5)) { animation-delay: .24s; }
   .cap-form > :global(:nth-child(6)) { animation-delay: .3s; }
  .nocam { position: absolute; inset: 0; display: grid; place-content: center; text-align: center; color: var(--brown); font-size: 22px; }
  .cap-bar { display: flex; justify-content: space-around; align-items: center; padding: 20px 0; }
  .cap-form { display: flex; flex-direction: column; gap: 10px; padding-top: 14px; }
  .cap-actions { display: flex; gap: 10px; }
  .cap-actions .pill { flex: 1; }
  @keyframes breathe { 50% { transform: scale(.97); opacity: .6; } }
  @keyframes fadeUp { from { opacity: 0; transform: translateY(10px); } }
  @keyframes twinkle { 50% { transform: scale(.75) rotate(15deg); opacity: .7; } }
  @keyframes shrinkAway { to { transform: scale(.55) rotate(-4deg); opacity: 0; filter: blur(6px); } }
  @keyframes stickIn { from { transform: scale(.5) rotate(-14deg); opacity: 0; } to { transform: rotate(-5deg); } }
  @keyframes drawRing { from { stroke-dasharray: 0 100; } to { stroke-dasharray: 100 0; } }
  .cap-day { font-size: 12px; color: var(--brown); background: var(--yellow-soft); border-radius: 999px; padding: 4px 12px; align-self: center; }
</style>
