/**
 * nosh-style long press (450 ms, cancelled by moving 8 px): calls `onHold(node)`
 * and swallows the click that follows, so a held card doesn't open.
 */
export function hold(node: HTMLElement, onHold: (node: HTMLElement) => void) {
  let timer: ReturnType<typeof setTimeout> | undefined, sx = 0, sy = 0, held = false;
  const stop = () => clearTimeout(timer);
  const down = (e: PointerEvent) => {
    held = false;
    sx = e.clientX;
    sy = e.clientY;
    timer = setTimeout(() => { held = true; navigator.vibrate?.(12); onHold(node); }, 450);
  };
  const move = (e: PointerEvent) => Math.hypot(e.clientX - sx, e.clientY - sy) > 8 && stop();
  const menu = (e: Event) => e.preventDefault();
  const click = (e: Event) => held && e.preventDefault();
  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', stop);
  node.addEventListener('pointercancel', stop);
  node.addEventListener('contextmenu', menu);
  node.addEventListener('click', click);
  return {
    destroy() {
      stop();
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('pointerup', stop);
      node.removeEventListener('pointercancel', stop);
      node.removeEventListener('contextmenu', menu);
      node.removeEventListener('click', click);
    },
  };
}
