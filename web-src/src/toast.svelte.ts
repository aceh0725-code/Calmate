// A short message at the bottom of the screen (lib/Toast.svelte shows it).
export const toastState = $state({ msg: '', on: false });
let timer: ReturnType<typeof setTimeout> | undefined;

export function toast(msg: string) {
  toastState.msg = msg;
  toastState.on = true;
  clearTimeout(timer);
  timer = setTimeout(() => (toastState.on = false), 2200);
}
