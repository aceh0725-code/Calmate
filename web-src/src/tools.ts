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

/**
 * Up to two short notes on one meal, like nosh's tips but from fixed rules (WHO:
 * sodium < 2000 mg and free sugar < 50 g a day; fat < 35% and protein 10-35% of kcal).
 * Returns i18n keys with their numbers.
 */
export function tips(m: Meal, goal: number): [string, Record<string, number>][] {
  const kcal = kcalOf(m);
  if (!m.items.length || !kcal) return [];
  const has = (k: 'sodium' | 'sugar' | 'fiber' | 'protein' | 'fat') => m.items.some((i) => i[k] != null);
  const out: [string, Record<string, number>][] = [];
  const na = macro(m, 'sodium'), share = Math.round((kcal / goal) * 100);
  if (has('sodium') && na >= 1000) out.push(['mtip.salt', { mg: na, p: Math.round(na / 20) }]);
  if (share >= 50) out.push(['mtip.big', { p: share }]);
  if (has('fat') && (macro(m, 'fat') * 9) / kcal > 0.4) out.push(['mtip.fat', {}]);
  if (has('sugar') && macro(m, 'sugar') >= 25) out.push(['mtip.sugar', { g: macro(m, 'sugar') }]);
  if (has('fiber') && kcal >= 300 && macro(m, 'fiber') < 3) out.push(['mtip.veg', {}]);
  if (has('protein') && (macro(m, 'protein') * 4) / kcal >= 0.25) out.push(['mtip.protein', { g: macro(m, 'protein') }]);
  if (!out.length) out.push(['mtip.ok', {}]);
  return out.slice(0, 2);
}
