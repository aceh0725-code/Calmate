// Bottom sheets: `openSheet(Component, props)` shows one above the app and
// resolves when it closes. The component gets a `close(value)` prop.
/** @type {{ id: number, Comp: any, props: any, done: (v: any) => void, out: boolean }[]} */
export const sheets = $state([]);
let next = 1;

export function openSheet(Comp, props = {}) {
  return new Promise((resolve) => {
    sheets.push({ id: next++, Comp, props, done: resolve, out: false });
  });
}

export function closeSheet(id, value) {
  const s = sheets.find((x) => x.id === id);
  if (!s || s.out) return;
  s.out = true; // plays the slide-down, then goes
  setTimeout(() => {
    const i = sheets.findIndex((x) => x.id === id);
    if (i >= 0) sheets.splice(i, 1);
    s.done(value);
  }, 220);
}
