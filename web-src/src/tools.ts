// CalJimi-style helpers on the home screen (the sheets live in sheets/):
// what is left today and the fasting timer.
import { me } from './store.svelte.ts';
import { kcalOf, macro } from './ui.ts';
import type { Day, Meal } from './types.ts';

export const EXERCISES = ['walk', 'brisk', 'run', 'cycle', 'swim', 'gym', 'yoga', 'hike', 'dance', 'stairs', 'badminton', 'ball'];

/** What is left today: goal − eaten + burned. */
export function budget(d: Day | undefined) {
  const eaten = Math.round(d?.total_kcal || 0), burned = Math.round(d?.burned || 0);
  return { eaten, burned, left: me().kcal_goal - eaten + burned };
}

export const FASTS = [14, 16, 18, 20];

/** Seconds fasted so far and the goal, or null when not fasting. */
export function fasting(now = Date.now()) {
  const { fast_start, fast_hours } = me();
  if (!fast_start) return null;
  const done = now / 1000 - fast_start, goal = fast_hours * 3600;
  return { done, goal, left: Math.max(0, goal - done) };
}

export const hm = (s: number) => `${Math.floor(s / 3600)}:${String(Math.floor((s % 3600) / 60)).padStart(2, '0')}`;

const KINDS: [string, RegExp][] = [
  ['soup', /국|탕|찌개|전골|汤|锅/],
  ['fried', /튀김|치킨|돈까스|탕수육|까스|炸|脆/],
  ['noodle', /면|국수|라면|짜장|파스타|粉|面/],
  ['dessert', /케이크|빵|쿠키|아이스|떡|디저트|蛋糕|面包|饼干|冰|甜/],
];
// Which base keys have a kind-specific line, and how many plain variants (key, key2).
const KIND_KEY: Record<string, string> = { 'mtip.salt': 'soup', 'mtip.fat': 'fried', 'mtip.sugar': 'dessert', 'mtip.veg': 'noodle' };
const HAS2 = new Set(['mtip.salt', 'mtip.big', 'mtip.fat', 'mtip.sugar', 'mtip.veg', 'mtip.protein', 'mtip.ok']);

/**
 * Up to two short notes on one meal, like nosh's tips but from fixed rules (WHO:
 * sodium < 2000 mg and free sugar < 50 g a day; fat < 35% and protein 10-35% of kcal).
 * Returns i18n keys with their numbers; {name} is the first dish. The wording varies by
 * dish kind (soup, fried, noodles, dessert) and, stably, by meal id.
 */
export function tips(m: Meal, goal: number): [string, Record<string, number | string>][] {
  const kcal = kcalOf(m);
  if (!m.items.length || !kcal) return [];
  const has = (k: 'sodium' | 'sugar' | 'fiber' | 'protein' | 'fat') => m.items.some((i) => i[k] != null);
  const name = m.items[0].label;
  const kind = KINDS.find(([, re]) => re.test(name))?.[0];
  const out: [string, Record<string, number | string>][] = [];
  const add = (base: string, v: Record<string, number> = {}) => {
    let key = base;
    if (kind && KIND_KEY[base] === kind) key = `${base}.${kind}`;
    else if (HAS2.has(base) && m.id % 2) key = `${base}2`;
    out.push([key, { ...v, name }]);
  };
  const na = macro(m, 'sodium'), share = Math.round((kcal / goal) * 100);
  if (has('sodium') && na >= 1000) add('mtip.salt', { mg: na, p: Math.round(na / 20) });
  if (share >= 50) add('mtip.big', { p: share });
  if (has('fat') && (macro(m, 'fat') * 9) / kcal > 0.4) add('mtip.fat');
  if (has('sugar') && macro(m, 'sugar') >= 25) add('mtip.sugar', { g: macro(m, 'sugar') });
  if (has('fiber') && kcal >= 300 && macro(m, 'fiber') < 3) add('mtip.veg');
  if (has('protein') && (macro(m, 'protein') * 4) / kcal >= 0.25) add('mtip.protein', { g: macro(m, 'protein') });
  if (!out.length) add('mtip.ok');
  return out.slice(0, 2);
}
