// Background music: an original 8-bar loop (C–Am–F–G, 92 BPM) synthesized with
// WebAudio — music-box melody, soft bass, plucked chords, a quiet shaker.
// No audio file to download: the loop is rendered once (OfflineAudioContext, ~0.4 s
// of work on the audio thread, 2.7 MB) and then just repeats, instead of building notes 10 times a second.
// On unless turned off in the menu; browsers only allow sound after a tap, so a saved
// "on" starts at the first touch. It pauses while the app is in the background.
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

let ctx: AudioContext | undefined, out: GainNode | undefined, src: AudioBufferSourceNode | undefined;
let loop: Promise<AudioBuffer> | undefined, stopping: ReturnType<typeof setTimeout> | undefined;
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

async function play() {
  clearTimeout(stopping);
  ctx = audio(); // shared with the sound effects
  if (!out) {
    out = ctx.createGain();
    out.gain.value = 0;
    out.connect(ctx.destination);
  }
  ctx.resume();
  out.gain.cancelScheduledValues(ctx.currentTime);
  out.gain.setTargetAtTime(0.28, ctx.currentTime, 0.6); // fade in
  if (src) return;
  const buffer = await (loop ||= render());
  if (src || !bgmOn()) return;
  src = ctx.createBufferSource();
  src.buffer = buffer;
  src.loop = true;
  src.connect(out);
  src.start();
}

function stop() {
  if (!ctx || !out) return;
  out.gain.setTargetAtTime(0, ctx.currentTime, 0.25);
  clearTimeout(stopping);
  stopping = setTimeout(() => {
    src?.stop();
    src?.disconnect();
    src = undefined;
    ctx?.suspend();
  }, 1200);
}

const RATE = 32000; // the overtones reach ~8.4 kHz, the shaker a little above; mono
const LOOP = MELODY.length * 8 * EIGHTH;

/** Plays the 8 bars once offline plus their echo tail, which is folded onto the start so the loop is seamless. */
async function render(): Promise<AudioBuffer> {
  const len = Math.round(LOOP * RATE);
  const tail = Math.round(3 * RATE); // the echo (×0.28 per repeat) is inaudible after ~3 s
  const ac = new OfflineAudioContext(1, len + tail, RATE);
  const out = ac.createGain();
  out.connect(ac.destination);
  // A soft echo makes the music box sound roomier.
  const echo = ac.createDelay(1);
  echo.delayTime.value = EIGHTH * 3;
  const fb = ac.createGain(), wet = ac.createGain();
  fb.gain.value = 0.28;
  wet.gain.value = 0.22;
  echo.connect(fb).connect(echo);
  echo.connect(wet).connect(out);
  const noise = ac.createBuffer(1, Math.round(RATE * 0.06), RATE);
  const nd = noise.getChannelData(0);
  for (let i = 0; i < nd.length; i++) nd[i] = (Math.random() * 2 - 1) * (1 - i / nd.length);

  const env = (t: number, peak: number, decay: number) => {
    const g = ac.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(peak, t + 0.006);
    g.gain.exponentialRampToValueAtTime(0.0001, t + decay);
    return g;
  };
  const osc = (type: OscillatorType, f: number, t: number, len: number, dest: AudioNode) => {
    const o = ac.createOscillator();
    o.type = type;
    o.frequency.value = f;
    o.connect(dest);
    o.start(t);
    o.stop(t + len);
  };
  /** Music box / marimba: a sine with a fast-fading bright overtone. */
  const chime = (t: number, m: number, held: number) => {
    const decay = Math.max(0.7, held + 0.4);
    const g = env(t, 0.5, decay);
    g.connect(out);
    g.connect(echo);
    osc('sine', hz(m), t, decay, g);
    const hi = env(t, 0.12, 0.18);
    hi.connect(g);
    osc('sine', hz(m) * 4, t, 0.2, hi);
  };
  const bass = (t: number, m: number) => {
    const lp = ac.createBiquadFilter();
    lp.frequency.value = 500;
    const g = env(t, 0.55, 0.5);
    lp.connect(g).connect(out);
    osc('triangle', hz(m), t, 0.55, lp);
  };
  const pluck = (t: number, m: number) => {
    const g = env(t, 0.09, 0.28);
    g.connect(out);
    osc('triangle', hz(m), t, 0.3, g);
  };
  const shaker = (t: number, level: number) => {
    const s = ac.createBufferSource();
    s.buffer = noise;
    const hp = ac.createBiquadFilter();
    hp.type = 'highpass';
    hp.frequency.value = 6000;
    const g = ac.createGain();
    g.gain.value = level;
    s.connect(hp).connect(g).connect(out);
    s.start(t);
  };

  for (let step = 0; step < MELODY.length * 8; step++) {
    const t = step * EIGHTH;
    const bar = (step >> 3) % MELODY.length, e = step & 7;
    const [root, triad] = CHORDS[bar % CHORDS.length];
    const note = MELODY[bar][e];
    if (typeof note === 'number') {
      let held = 1;
      while (e + held < 8 && MELODY[bar][e + held] === _) held++;
      chime(t, note, held * EIGHTH);
    }
    if (e === 0 || e === 4) bass(t, e === 0 ? root : root + 7);
    if (e === 2 || e === 6) triad.forEach((m, i) => pluck(t + i * 0.014, m));
    if (e & 1) shaker(t, e === 3 || e === 7 ? 0.05 : 0.03);
  }
  const full = (await ac.startRendering()).getChannelData(0);
  for (let i = 0; i < tail; i++) full[i] += full[len + i];
  const one = new AudioBuffer({ length: len, numberOfChannels: 1, sampleRate: RATE });
  one.copyToChannel(full.subarray(0, len), 0);
  return one;
}
