<!--
  nosh-style capture: live camera inside a dashed frame, shutter / album.
  The phone cuts the sticker out itself (client → laptop → NAS order); if it
  can't, the photo goes up alone and the server cuts it out.
-->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import * as outbox from '../outbox.ts';
  import { S, refreshLocal, sync, friendOf, go } from '../store.svelte.ts';
  import { icon, MEAL_KINDS, mealLabel, mealTypeNow, dayOf } from '../ui.ts';
  import { toast } from '../toast.svelte.ts';
  import { t } from '../i18n.svelte.ts';
  import { decodePhoto, takenAt } from '../photo.ts';
  import { sfx } from '../sound.ts';
  import Chips from '../lib/Chips.svelte';
  import FoodPick from '../lib/FoodPick.svelte';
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
  onDestroy(() => { gen++; stopCamera(); clearInterval(ticker); if (shot) URL.revokeObjectURL(shot.photoUrl); });

  const close = () => (history.length > 1 ? history.back() : go('#/'));

  /** Long side ≤ 1024px JPEG (about 150KB) plus the bitmap for the cutout. */
  async function shrink(source: CanvasImageSource, w: number, hgt: number) {
    const k = Math.min(1, 1024 / Math.max(w, hgt));
    const c = document.createElement('canvas');
    c.width = Math.round(w * k);
    c.height = Math.round(hgt * k);
    c.getContext('2d')!.drawImage(source, 0, 0, c.width, c.height);
    const blob = await new Promise<Blob>((ok, no) => c.toBlob((b) => (b ? ok(b) : no(new Error('encode failed'))), 'image/jpeg', 0.85));
    return { blob, bitmap: await createImageBitmap(c) };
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
      review({ ...(await shrink(bm, bm.width, bm.height)), taken });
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
  let food: Food | null = null; // picked from the nutrition DB

  async function review({ blob, bitmap, taken = null }: { blob: Blob; bitmap: ImageBitmap; taken?: Date | null }) {
    gen++;
    stopCamera();
    shot = { blob, photoUrl: URL.createObjectURL(blob) };
    // An album photo goes to the day and meal it was taken at (EXIF), a new shot to now.
    type = mealTypeNow(taken || new Date());
    day = taken ? dayOf(taken) : (S.day > S.today ? S.today : S.day);
    // The status pill cycles while the phone works, like a little progress story.
    const steps = ['cap.cutting', 'cap.shaping', 'cap.almost'];
    let i = 0;
    ticker = setInterval(() => { if (i < steps.length - 1) step = steps[++i]; }, 1600);
    const mine = shot;
    try {
      const { makeSticker } = await import('../cutout.ts'); // ~15MB WASM, loaded only here
      const r = await Promise.race([makeSticker(bitmap), new Promise<never>((_, rej) => setTimeout(() => rej(new Error('timeout')), 25000))]);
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
    clearInterval(ticker);
    ready = true;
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
    name = note = '';
    kcal = null;
    food = null;
  }

  /** The typed food as one item; a DB pick brings its nutrients, scaled to the kcal typed. */
  function item(label: string): Item {
    const kc = +(kcal ?? 0) || 0;
    if (!food) return { label, kcal: kc, grams: 0, food_id: null, carb: null, protein: null, fat: null, fiber: null, sugar: null, sodium: null };
    // A changed kcal means a bigger or smaller portion: scale the rest with it.
    const k = food.kcal ? kc / food.kcal : 1;
    const of = (v: number | null) => (v == null ? null : Math.round(v * k * 10) / 10);
    return { label, kcal: kc, food_id: food.id, grams: of(food.amount) ?? 0, carb: of(food.carb), protein: of(food.protein), fat: of(food.fat),
      fiber: of(food.fiber), sugar: of(food.sugar), sodium: of(food.sodium) };
  }

  async function save() {
    if (!shot) return;
    saving = true;
    sfx('stick');
    const items = name.trim() ? [item(name.trim())] : [];
    await outbox.add({ day, meal_type: type, owner: forFriend || undefined, photo: shot.blob, sticker, items, note: note.trim() });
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
      <Chips options={MEAL_KINDS} bind:value={type} label={mealLabel} />
      <FoodPick bind:value={name} placeholder={t('cap.name')} maxlength={60} onpick={(f) => { food = f; if (f) kcal = f.kcal; }} />
      <input placeholder="kcal" type="number" inputmode="numeric" min="0" bind:value={kcal} />
      <textarea placeholder={t('cap.note')} rows="2" maxlength="120" bind:value={note}></textarea>
      <div class="cap-actions">
        <button class="ghost" onclick={retake}>{t('cap.retake')}</button>
        <button class="pill" disabled={!ready || saving} onclick={save}>{ready ? t('cap.stick') : t('cap.cuttingBtn')}</button>
      </div>
    </div>
  {/if}
</main>
