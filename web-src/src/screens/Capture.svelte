<!--
  nosh-style capture: live camera inside a dashed frame, shutter / album.
  The phone cuts the sticker out itself (client → laptop → NAS order); if it
  can't, the photo goes up alone and the server cuts it out.
-->
<script>
  import { onDestroy } from 'svelte';
  import * as outbox from '../outbox.js';
  import { S, refreshLocal, sync, friendOf, go } from '../store.svelte.js';
  import { icon, toast, MEAL_KINDS, mealLabel, mealTypeNow, dayOf } from '../ui.js';
  import { t } from '../i18n.svelte.js';
  import { decodePhoto, takenAt } from '../photo.js';
  import { sfx } from '../sound.js';
  import Chips from '../lib/Chips.svelte';
  import FoodPick from '../lib/FoodPick.svelte';

  let { forFriend } = $props(); // friend's user id, 0 for my own diary

  let video = $state(null);
  let fileInput = $state(null);
  let stream = null;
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
        video.srcObject = s;
      })
      .catch(() => { if (my === gen) nocam = true; });
  }

  $effect(() => { if (video && !shot) startCamera(); });
  onDestroy(() => { gen++; stopCamera(); clearInterval(ticker); if (shot) URL.revokeObjectURL(shot.photoUrl); });

  const close = () => (history.length > 1 ? history.back() : go('#/'));

  /** Long side ≤ 1024px JPEG (about 150KB) plus the bitmap for the cutout. */
  async function shrink(source, w, hgt) {
    const k = Math.min(1, 1024 / Math.max(w, hgt));
    const c = document.createElement('canvas');
    c.width = Math.round(w * k);
    c.height = Math.round(hgt * k);
    c.getContext('2d').drawImage(source, 0, 0, c.width, c.height);
    const blob = await new Promise((r) => c.toBlob(r, 'image/jpeg', 0.85));
    return { blob, bitmap: await createImageBitmap(c) };
  }

  async function shoot() {
    if (!video?.videoWidth) return toast(t('cap.notReady'));
    sfx('shutter');
    review(await shrink(video, video.videoWidth, video.videoHeight));
  }

  async function fromFile() {
    const f = fileInput.files[0];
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
  let shot = $state(null); // { blob, photoUrl }
  let stickerUrl = $state(null);
  let sticker = null;
  let ready = $state(false);
  let saving = $state(false);
  let step = $state('cap.cutting');
  let failed = $state(false);
  let ticker;
  let type = $state('');
  let day = $state('');
  let name = $state(''), kcal = $state(null), note = $state('');
  let food = null; // picked from the nutrition DB

  async function review({ blob, bitmap, taken = null }) {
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
      const { makeSticker } = await import('../cutout.js'); // ~15MB WASM, loaded only here
      const r = await Promise.race([makeSticker(bitmap), new Promise((_, rej) => setTimeout(() => rej(new Error('timeout')), 25000))]);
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
    URL.revokeObjectURL(shot.photoUrl);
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

  async function save() {
    saving = true;
    sfx('stick');
    const items = name.trim() ? [{ label: name.trim(), grams: 0, kcal: +kcal || 0 }] : [];
    if (food && items[0]) {
      // A changed kcal means a bigger or smaller portion: scale the rest with it.
      const k = food.kcal ? items[0].kcal / food.kcal : 1;
      const of = (v) => v == null ? null : Math.round(v * k * 10) / 10;
      Object.assign(items[0], { food_id: food.id, grams: of(food.amount), carb: of(food.carb), protein: of(food.protein), fat: of(food.fat),
        fiber: of(food.fiber), sugar: of(food.sugar), sodium: of(food.sodium) });
    }
    await outbox.add({ day, meal_type: type, owner: forFriend || undefined, photo: shot.blob, sticker, items, note: note.trim() });
    go(forFriend ? '#/friend' : '#/');
    await refreshLocal();
    sync();
  }

  const sparks = [[8, 18, 0.55], [86, 10, 0.7], [90, 78, 0.85]];
</script>

<main class="capture">
  <div class="cap-top">{forFriend ? t('cap.forFriend', { name: friendOf(forFriend)?.nickname }) : t('cap.title')}</div>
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
      <button class="ibtn" aria-label={t('album')} onclick={() => fileInput.click()}>{@html icon.album}</button>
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
