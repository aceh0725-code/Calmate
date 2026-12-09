// Screens and sheets other than home and login load on first use, which keeps the
// first download small. preload() then fetches them all in the background so the
// service worker has them before the phone goes offline.
export const SCREENS = {
  friend: () => import('./screens/Friend.svelte'),
  friends: () => import('./screens/Friends.svelte'),
  history: () => import('./screens/History.svelte'),
  report: () => import('./screens/Report.svelte'),
  meal: () => import('./screens/Detail.svelte'),
  capture: () => import('./screens/Capture.svelte'),
  me: () => import('./screens/Me.svelte'),
};

export const SHEETS = {
  goal: () => import('./sheets/Goal.svelte'),
  calendar: () => import('./sheets/Calendar.svelte'),
  weight: () => import('./sheets/Weight.svelte'),
  exercise: () => import('./sheets/Exercise.svelte'),
  canEat: () => import('./sheets/CanEat.svelte'),
  compare: () => import('./sheets/Compare.svelte'),
  fast: () => import('./sheets/Fast.svelte'),
  more: () => import('./sheets/More.svelte'),
  edit: () => import('./sheets/Edit.svelte'),
  unfriend: () => import('./sheets/Unfriend.svelte'),
  install: () => import('./sheets/Install.svelte'),
};

export function preload() {
  const all = [...Object.values(SCREENS), ...Object.values(SHEETS)];
  const go = () => all.forEach((load) => load().catch(() => {})); // offline: next launch tries again
  'requestIdleCallback' in window ? requestIdleCallback(go, { timeout: 4000 }) : setTimeout(go, 2000);
}
