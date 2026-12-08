// Bottom sheets: `openSheet(Component, props)` shows one above the app and
// resolves when it closes. The component gets a `close(value)` prop.
import type { Component, ComponentProps } from 'svelte';

/** What every sheet gets besides its own props. */
export interface SheetProps<R = void> { close: (value?: R) => void }

interface Open { id: number; Comp: Component<any>; props: Record<string, unknown>; done: (v: any) => void; out: boolean }
export const sheets: Open[] = $state([]);
let next = 1;

/** Resolves with what the sheet passed to `close` (undefined when dismissed). */
export function openSheet<C extends Component<any>>(
  Comp: C,
  props: Omit<ComponentProps<C>, 'close'> = {} as Omit<ComponentProps<C>, 'close'>,
): Promise<Parameters<ComponentProps<C>['close']>[0] | undefined> {
  return new Promise((resolve) => {
    sheets.push({ id: next++, Comp, props, done: resolve, out: false });
  });
}

/** openSheet for a sheet that is loaded on first use (see lazy.ts). */
export async function openLazy<C extends Component<any>>(
  load: () => Promise<{ default: C }>,
  props: Omit<ComponentProps<C>, 'close'> = {} as Omit<ComponentProps<C>, 'close'>,
) {
  return openSheet((await load()).default, props);
}

export function closeSheet(id: number, value?: unknown) {
  const s = sheets.find((x) => x.id === id);
  if (!s || s.out) return;
  s.out = true; // plays the slide-down, then goes
  setTimeout(() => {
    const i = sheets.findIndex((x) => x.id === id);
    if (i >= 0) sheets.splice(i, 1);
    s.done(value);
  }, 220);
}
