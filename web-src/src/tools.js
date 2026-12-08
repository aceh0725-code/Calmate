// CalJimi-style helpers on the home screen (the sheets live in sheets/):
// what is left today and the fasting timer.
import { S } from './store.svelte.js';

export const EXERCISES = ['walk', 'brisk', 'run', 'cycle', 'swim', 'gym', 'yoga', 'hike', 'dance', 'stairs', 'badminton', 'ball'];

/** What is left today: goal − eaten + burned. */
export function budget(d) {
  const eaten = Math.round(d?.total_kcal || 0), burned = Math.round(d?.burned || 0);
  return { eaten, burned, left: S.me.kcal_goal - eaten + burned };
}

export const FASTS = [14, 16, 18, 20];

/** Seconds fasted so far and the goal, or null when not fasting. */
export function fasting(now = Date.now()) {
  if (!S.me.fast_start) return null;
  const done = now / 1000 - S.me.fast_start, goal = S.me.fast_hours * 3600;
  return { done, goal, left: Math.max(0, goal - done) };
}

export const hm = (s) => `${Math.floor(s / 3600)}:${String(Math.floor((s % 3600) / 60)).padStart(2, '0')}`;
