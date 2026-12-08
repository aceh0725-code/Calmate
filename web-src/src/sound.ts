// Sound effects, synthesized on the spot with WebAudio (no audio files), and the
// one AudioContext they share with the background music (bgm.ts).
// On by default and quiet; the menu turns them off. On iPhone the "ambient"
// audio session follows the silent switch and mixes with the user's own music.
const KEY = 'sfx';
let ctx: AudioContext | undefined, bus: GainNode | undefined;

export function audio(): AudioContext {
  if (!ctx) {
    try { const n = navigator as { audioSession?: { type: string } }; if (n.audioSession) n.audioSession.type = 'ambient'; } catch {}
    ctx = new AudioContext();
  }
  if (ctx.state !== 'running' && document.visibilityState === 'visible') ctx.resume();
  return ctx;
}

export const sfxOn = () => localStorage.getItem(KEY) !== '0';
export const setSfx = (on: boolean) => localStorage.setItem(KEY, on ? '1' : '0');

export type Sfx = keyof typeof SOUNDS;
/** Plays one effect. */
export function sfx(name: Sfx) {
  if (!sfxOn()) return;
  const c = audio();
  if (!bus) {
    bus = c.createGain();
    bus.gain.value = 0.5;
    bus.connect(c.destination);
  }
  SOUNDS[name](c, c.currentTime + 0.01);
}

const hz = (m: number) => 440 * 2 ** ((m - 69) / 12);

interface Tone { f: number; f2?: number; type?: OscillatorType; peak?: number; len?: number; attack?: number }
/** A short tone: frequency may glide from `f` to `f2`; fast attack, exponential fade. */
function tone(c: AudioContext, t: number, { f, f2, type = 'sine', peak = 0.3, len = 0.15, attack = 0.004 }: Tone) {
  const o = c.createOscillator(), g = c.createGain();
  o.type = type;
  o.frequency.setValueAtTime(f, t);
  if (f2) o.frequency.exponentialRampToValueAtTime(f2, t + len * 0.8);
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(peak, t + attack);
  g.gain.exponentialRampToValueAtTime(0.0001, t + len);
  o.connect(g).connect(bus!);
  o.start(t);
  o.stop(t + len + 0.02);
}

/** Music-box bell: a sine plus a quick bright overtone. */
function bell(c: AudioContext, t: number, m: number, peak = 0.22, len = 0.6) {
  tone(c, t, { f: hz(m), peak, len });
  tone(c, t, { f: hz(m) * 4, peak: peak * 0.25, len: 0.12 });
}

let noise: AudioBuffer | undefined;
interface Hiss { len?: number; freq?: number; q?: number; peak?: number; type?: BiquadFilterType; f2?: number }
function hiss(c: AudioContext, t: number, { len = 0.05, freq = 3000, q = 0.8, peak = 0.3, type = 'bandpass', f2 }: Hiss) {
  if (!noise) {
    noise = c.createBuffer(1, c.sampleRate * 0.4, c.sampleRate);
    const d = noise.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
  }
  const s = c.createBufferSource(), flt = c.createBiquadFilter(), g = c.createGain();
  s.buffer = noise;
  flt.type = type;
  flt.frequency.setValueAtTime(freq, t);
  if (f2) flt.frequency.exponentialRampToValueAtTime(f2, t + len);
  flt.Q.value = q;
  g.gain.setValueAtTime(peak, t);
  g.gain.exponentialRampToValueAtTime(0.0001, t + len);
  s.connect(flt).connect(g).connect(bus!);
  s.start(t);
  s.stop(t + len + 0.02);
}

type Play = (c: AudioContext, t: number) => void;
const SOUNDS = {
  // Any button: a soft wooden tick.
  tap: (c, t) => tone(c, t, { f: 1400, f2: 700, peak: 0.12, len: 0.05 }),
  // Camera: two mechanical clicks.
  shutter: (c, t) => {
    hiss(c, t, { len: 0.035, freq: 2500, q: 1.2, peak: 0.6 });
    tone(c, t, { f: 180, f2: 90, peak: 0.25, len: 0.05 });
    hiss(c, t + 0.075, { len: 0.05, freq: 1800, q: 1, peak: 0.45 });
  },
  // Sticker cut out: a bubbly pop and two sparkles.
  pop: (c, t) => {
    tone(c, t, { f: 300, f2: 1100, peak: 0.3, len: 0.09 });
    bell(c, t + 0.08, 91, 0.12, 0.35);
    bell(c, t + 0.15, 96, 0.1, 0.4);
  },
  // Meal saved: a paper sticker slapped on, then a ding.
  stick: (c, t) => {
    tone(c, t, { f: 220, f2: 90, peak: 0.4, len: 0.12 });
    hiss(c, t, { len: 0.06, freq: 900, q: 0.6, peak: 0.25 });
    bell(c, t + 0.1, 88, 0.2, 0.7);
  },
  // Saved or became friends: a rising C–E–G.
  success: (c, t) => [84, 88, 91].forEach((m, i) => bell(c, t + i * 0.08, m, 0.18, 0.5)),
  // Reaction sent: three quick bubbles.
  cheer: (c, t) => [81, 86, 93].forEach((m, i) => tone(c, t + i * 0.06, { f: hz(m) * 0.8, f2: hz(m), peak: 0.22, len: 0.12 })),
  // Something failed: a low two-note "uh-oh".
  oops: (c, t) => {
    tone(c, t, { f: 392, f2: 370, type: 'triangle', peak: 0.3, len: 0.16 });
    tone(c, t + 0.16, { f: 311, f2: 262, type: 'triangle', peak: 0.3, len: 0.26 });
  },
  // Deleted: a falling whoosh.
  trash: (c, t) => {
    hiss(c, t, { len: 0.25, freq: 3000, f2: 300, q: 0.7, peak: 0.35, type: 'lowpass' });
    tone(c, t + 0.05, { f: 500, f2: 160, type: 'triangle', peak: 0.18, len: 0.22 });
  },
  // A notification arrived while the app is open.
  notify: (c, t) => { bell(c, t, 91, 0.22, 0.5); bell(c, t + 0.13, 96, 0.22, 0.8); },
} satisfies Record<string, Play>;
