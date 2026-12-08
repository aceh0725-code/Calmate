// nosh-style capture: live camera inside a dashed frame, shutter / album.
// The phone cuts the sticker out itself (client → laptop → NAS order); if it
// can't, the photo goes up alone and the server cuts it out.
import * as outbox from '../outbox.js';
import { S, refreshLocal, sync, render, friendOf } from '../store.js';
import { h, icon, toast, MEAL_KINDS, mealLabel, mealTypeNow, dayOf } from '../ui.js';
import { t } from '../i18n.js';
import { foodPick } from '../foodpick.js';
import { decodePhoto, takenAt } from '../photo.js';
import { sfx } from '../sound.js';

let cap = null; // { el, stream, forFriend: friend's user id, 0 for my own diary }

export function stopCapture() {
  cap?.stream?.getTracks().forEach((t) => t.stop());
  cap = null;
}

const close = () => history.length > 1 ? history.back() : (location.hash = '#/');

export function captureScreen(forFriend) {
  if (cap && cap.forFriend === forFriend) return cap.el;
  stopCapture();
  const video = h('video', { playsinline: true, muted: true, autoplay: true });
  const file = h('input', { type: 'file', accept: 'image/*,.heic,.heif,.avif', hidden: true, onchange: () => file.files[0] && fromFile(file.files[0]) });
  const stage = h('div', { class: 'stage' }, video, h('div', { class: 'frame' }));
  const el = h('main', { class: 'capture' },
    h('div', { class: 'cap-top' }, forFriend ? t('cap.forFriend', { name: friendOf(forFriend)?.nickname }) : t('cap.title')),
    stage,
    h('div', { class: 'cap-bar' },
      h('button', { class: 'ibtn', 'aria-label': t('close'), onclick: close, html: icon.close }),
      h('button', { class: 'shutter', 'aria-label': t('shoot'), onclick: shoot }),
      h('button', { class: 'ibtn', 'aria-label': t('album'), onclick: () => file.click(), html: icon.album }),
      file));
  cap = { el, stage, video, forFriend };

  navigator.mediaDevices?.getUserMedia({ video: { facingMode: 'environment', width: { ideal: 1920 }, height: { ideal: 1440 } }, audio: false })
    .then((s) => {
      if (!cap || cap.el !== el) return s.getTracks().forEach((t) => t.stop());
      cap.stream = s;
      video.srcObject = s;
    })
    .catch(() => stage.append(h('p', { class: 'nocam pen' }, t('cap.nocam'), h('br'), t('cap.nocamHint'))));
  return el;
}

/** Long side ≤ 1024px JPEG (about 150KB) plus the bitmap for the cutout. */
async function shrink(source, w, hgt) {
  const k = Math.min(1, 1024 / Math.max(w, hgt));
  const c = h('canvas', { width: Math.round(w * k), height: Math.round(hgt * k) });
  c.getContext('2d').drawImage(source, 0, 0, c.width, c.height);
  const blob = await new Promise((r) => c.toBlob(r, 'image/jpeg', 0.85));
  return { blob, bitmap: await createImageBitmap(c) };
}

async function shoot() {
  const v = cap?.video;
  if (!v?.videoWidth) return toast(t('cap.notReady'));
  sfx('shutter');
  const shot = await shrink(v, v.videoWidth, v.videoHeight);
  review(shot);
}

async function fromFile(f) {
  try {
    const [bm, taken] = await Promise.all([decodePhoto(f), takenAt(f)]);
    review({ ...(await shrink(bm, bm.width, bm.height)), taken });
  } catch {
    sfx('oops');
    toast(t('cap.badPhoto'));
  }
}

async function review({ blob, bitmap, taken = null }) {
  const me = cap;
  me.stream?.getTracks().forEach((t) => t.stop());
  const photoUrl = URL.createObjectURL(blob);
  const stage = me.stage;
  stage.replaceChildren(h('img', { class: 'shot', src: photoUrl }), h('div', { class: 'frame cutting' }), h('div', { class: 'cut-msg pen' }, t('cap.cutting')));

  // Form for the meal, like nosh's quick note.
  // An album photo goes to the day and meal it was taken at (EXIF), a new shot to now.
  let type = mealTypeNow(taken || new Date());
  const day = taken ? dayOf(taken) : (S.day > S.today ? S.today : S.day);
  const chips = h('div', { class: 'chips' }, MEAL_KINDS.map((k) =>
    h('button', { type: 'button', class: k === type ? 'on' : '', onclick: (e) => { type = k; [...chips.children].forEach((c) => c.classList.toggle('on', c === e.currentTarget)); } }, mealLabel(k))));
  const name = h('input', { placeholder: t('cap.name'), maxlength: 60 });
  const kcal = h('input', { placeholder: 'kcal', type: 'number', inputmode: 'numeric', min: 0 });
  let food = null; // picked from the nutrition DB
  const nameBox = foodPick(name, (f) => { food = f; if (f) kcal.value = f.kcal; });
  const note = h('textarea', { placeholder: t('cap.note'), rows: 2, maxlength: 120 });
  let sticker = null;
  const save = h('button', { class: 'pill', disabled: true }, t('cap.cuttingBtn'));
  save.onclick = async () => {
    save.disabled = true;
    sfx('stick');
    const items = name.value.trim() ? [{ label: name.value.trim(), grams: 0, kcal: +kcal.value || 0 }] : [];
    if (food && items[0]) {
      // A changed kcal means a bigger or smaller portion: scale the rest with it.
      const k = food.kcal ? items[0].kcal / food.kcal : 1;
      const of = (v) => v == null ? null : Math.round(v * k * 10) / 10;
      Object.assign(items[0], { food_id: food.id, grams: of(food.amount), carb: of(food.carb), protein: of(food.protein), fat: of(food.fat),
        fiber: of(food.fiber), sugar: of(food.sugar), sodium: of(food.sodium) });
    }
    await outbox.add({
      day,
      meal_type: type,
      owner: me.forFriend || undefined,
      photo: blob,
      sticker,
      items,
      note: note.value.trim(),
    });
    URL.revokeObjectURL(photoUrl);
    stopCapture();
    location.hash = me.forFriend ? '#/friend' : '#/';
    await refreshLocal();
    sync();
  };
  me.el.querySelector('.cap-bar').replaceWith(h('div', { class: 'cap-form' },
    day !== S.day && h('div', { class: 'cap-day' }, t('cap.takenOn', { m: +day.slice(5, 7), d: +day.slice(8) })),
    chips, nameBox, kcal, note,
    h('div', { class: 'cap-actions' }, h('button', { class: 'ghost', onclick: () => { stopCapture(); render(); } }, t('cap.retake')), save)));

  try {
    const { makeSticker } = await import('../cutout.js'); // ~15MB WASM, loaded only here
    const r = await Promise.race([makeSticker(bitmap), new Promise((_, rej) => setTimeout(() => rej(new Error('timeout')), 25000))]);
    if (!r) throw new Error('no food found');
    sticker = r.blob;
    sfx('pop');
    const url = URL.createObjectURL(r.blob);
    stage.replaceChildren(h('img', { class: 'shot blur', src: photoUrl }), h('img', { class: 'sticker-pop', src: url }));
  } catch (e) {
    console.warn('on-device cutout failed, the server will do it', e);
    stage.querySelector('.cut-msg').textContent = t('cap.server');
    stage.querySelector('.frame').classList.remove('cutting');
  }
  save.disabled = false;
  save.textContent = t('cap.stick');
}
