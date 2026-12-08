// Background music: an original 8-bar loop (C–Am–F–G, 92 BPM) played live with
// WebAudio — music-box melody, soft bass, plucked chords, a quiet shaker.
// No audio file to download. Off unless turned on in the menu; browsers only
// allow sound after a tap, so a saved "on" starts at the first touch. It pauses
// while the app is in the background.
import { audio } from './sound.ts';

const KEY = 'bgm';
const BPM = 92;
const EIGHTH = 60 / BPM / 2;
const _ = '-'; // hold the previous note
// Melody in eighth notes (MIDI numbers, null = rest), one array per bar.
const MELODY: (number | null | typeof _)[][] = [
  [76, 79, 81, 79, 76, null, 74, 76],
  [72, null, 69, 72, 76, _, _, null],
  [77, 76, 77, 81, 79, _, 76, null],
  [74, 76, 79, _, _, null, null, null],
  [79, 81, 79, 76, 79, null, 84, _],
  [81, 79, 76, _, 72, 74, 76, null],
  [77, null, 81, 79, 77, 76, 74, null],
  [74, 76, 74, 71, 72, _, _, null],
];
// Chord per bar: bass root, then the plucked triad.
const CHORDS: [number, number[]][] = [[48, [60, 64, 67]], [45, [57, 60, 64]], [41, [57, 60, 65]], [43, [55, 59, 62]]];
const hz = (m: number) => 440 * 2 ** ((m - 69) / 12);

// Set up together on the first play().
let ctx: AudioContext | undefined, out!: GainNode, echo!: DelayNode, noise!: AudioBuffer;
let timer: ReturnType<typeof setInterval> | undefined, step = 0, next = 0;
export const bgmOn = () => localStorage.getItem(KEY) !== '0'; // on unless turned off

export function setBgm(on: boolean) {
  localStorage.setItem(KEY, on ? '1' : '0');
  on ? play() : stop();
}

/** Call once at start: resumes a saved "on" at the first tap. */
export function initBgm() {
  if (!bgmOn()) return;
  const go = () => { if (bgmOn()) play(); };
  addEventListener('pointerdown', go, { once: true });
}

document.addEventListener('visibilitychange', () => {
  if (!ctx) return;
  if (document.visibilityState === 'hidden') ctx.suspend();
  else if (bgmOn()) ctx.resume();
});

function play() {
  const ctx = setup();
  ctx.resume();
  out.gain.cancelScheduledValues(ctx.currentTime);
  out.gain.setTargetAtTime(0.28, ctx.currentTime, 0.6); // fade in
  if (!timer) {
    next = ctx.currentTime + 0.1;
    timer = setInterval(schedule, 100);
  }
}

function stop() {
  if (!ctx) return;
  out.gain.setTargetAtTime(0, ctx.currentTime, 0.25);
  clearInterval(timer);
  timer = undefined;
  setTimeout(() => !bgmOn() && ctx?.suspend(), 1200);
}

function setup(): AudioContext {
  if (ctx) return ctx;
  ctx = audio(); // shared with the sound effects
  out = ctx.createGain();
  out.gain.value = 0;
  out.connect(ctx.destination);
  // A soft echo makes the music box sound roomier.
  echo = ctx.createDelay(1);
  echo.delayTime.value = EIGHTH * 3;
  const fb = ctx.createGain(), wet = ctx.createGain();
  fb.gain.value = 0.28;
  wet.gain.value = 0.22;
  echo.connect(fb).connect(echo);
  echo.connect(wet).connect(out);
  noise = ctx.createBuffer(1, ctx.sampleRate * 0.06, ctx.sampleRate);
  const d = noise.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / d.length);
  return ctx;
}

/** Queues the notes of the next ~0.3 s (lookahead keeps timing steady). */
function schedule() {
  const ctx = setup();
  while (next < ctx.currentTime + 0.3) {
    const bar = (step >> 3) % MELODY.length, e = step & 7;
    const [root, triad] = CHORDS[bar % CHORDS.length];
    const note = MELODY[bar][e];
    if (typeof note === 'number') {
      let held = 1;
      while (e + held < 8 && MELODY[bar][e + held] === _) held++;
      chime(next, note, held * EIGHTH);
    }
    if (e === 0 || e === 4) bass(next, e === 0 ? root : root + 7);
    if (e === 2 || e === 6) triad.forEach((m, i) => pluck(next + i * 0.014, m));
    if (e & 1) shaker(next, e === 3 || e === 7 ? 0.05 : 0.03);
    next += EIGHTH;
    step++;
  }
}

function env(t: number, peak: number, decay: number) {
  const g = setup().createGain();
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(peak, t + 0.006);
  g.gain.exponentialRampToValueAtTime(0.0001, t + decay);
  return g;
}

function osc(type: OscillatorType, f: number, t: number, len: number, dest: AudioNode) {
  const o = setup().createOscillator();
  o.type = type;
  o.frequency.value = f;
  o.connect(dest);
  o.start(t);
  o.stop(t + len);
}

/** Music box / marimba: a sine with a fast-fading bright overtone. */
function chime(t: number, m: number, held: number) {
  const decay = Math.max(0.7, held + 0.4);
  const g = env(t, 0.5, decay);
  g.connect(out);
  g.connect(echo);
  osc('sine', hz(m), t, decay, g);
  const hi = env(t, 0.12, 0.18);
  hi.connect(g);
  osc('sine', hz(m) * 4, t, 0.2, hi);
}

function bass(t: number, m: number) {
  const lp = setup().createBiquadFilter();
  lp.frequency.value = 500;
  const g = env(t, 0.55, 0.5);
  lp.connect(g).connect(out);
  osc('triangle', hz(m), t, 0.55, lp);
}

function pluck(t: number, m: number) {
  const g = env(t, 0.09, 0.28);
  g.connect(out);
  osc('triangle', hz(m), t, 0.3, g);
}

function shaker(t: number, level: number) {
  const ctx = setup();
  const s = ctx.createBufferSource();
  s.buffer = noise;
  const hp = ctx.createBiquadFilter();
  hp.type = 'highpass';
  hp.frequency.value = 6000;
  const g = ctx.createGain();
  g.gain.value = level;
  s.connect(hp).connect(g).connect(out);
  s.start(t);
}
