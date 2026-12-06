// Touchpads report horizontal two-finger swipes as a stream of wheel events.
export function weekWheelSwipe(node: HTMLElement, step?: (direction: number) => void) {
  let lastEvent = -Infinity;
  let distance = 0;
  let stepped = false;

  function wheel(event: WheelEvent) {
    if (!step || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;

    const now = event.timeStamp;
    if (now - lastEvent > 240) {
      distance = 0;
      stepped = false;
    }
    lastEvent = now;
    if (!event.deltaX || Math.abs(event.deltaX) < 1.5 * Math.abs(event.deltaY)) return;
    if (event.cancelable) event.preventDefault();

    // Consume the momentum tail without advancing several weeks from one swipe.
    if (stepped) return;
    const mode = event.deltaMode;
    const unit = mode === WheelEvent.DOM_DELTA_PAGE ? node.clientWidth : mode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
    distance += event.deltaX * unit;
    if (Math.abs(distance) >= 52) {
      stepped = true;
      step(Math.sign(distance));
    }
  }

  node.addEventListener('wheel', wheel, { passive: false });
  return {
    update(next?: (direction: number) => void) {
      if (step === next) return;
      step = next;
      distance = 0;
      stepped = false;
    },
    destroy() { node.removeEventListener('wheel', wheel); }
  };
}
