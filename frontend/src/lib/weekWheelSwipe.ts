function canScrollVertically(target: Element, boundary: HTMLElement, delta: number) {
  for (let el: Element | null = target; el; el = el.parentElement) {
    const remaining = delta > 0 ? el.scrollHeight - el.clientHeight - el.scrollTop : el.scrollTop;
    if (remaining > 1 && /^(auto|scroll|overlay)$/.test(getComputedStyle(el).overflowY)) return true;
    if (el === boundary) break;
  }
  return false;
}

export function weekWheelSwipe(node: HTMLElement, step?: (direction: number) => void) {
  let lastEvent = -Infinity;
  let distance = 0;
  let consumed = false;
  let lastDirection = 0;

  function wheel(event: WheelEvent) {
    if (!step || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
    const target = event.target;
    if (!(target instanceof Element) || target.closest('dialog, [role="dialog"], input, select, textarea, [contenteditable="true"]')) return;

    const mode = event.deltaMode;
    const x = Math.abs(event.deltaX), y = Math.abs(event.deltaY);
    if ((!x && !y) || Math.max(x, y) < 1.5 * Math.min(x, y)) return;
    const horizontal = x > y;
    const delta = horizontal ? event.deltaX : event.deltaY;
    const direction = Math.sign(delta);
    if (event.timeStamp - lastEvent > 240 || direction !== lastDirection) {
      distance = 0;
      consumed = false;
    }
    lastEvent = event.timeStamp;
    lastDirection = direction;
    if (!horizontal && canScrollVertically(target, node, delta)) {
      // Reaching the bottom of a list during one gesture must not also turn the week.
      consumed = true;
      return;
    }
    if (event.cancelable) event.preventDefault();

    if (consumed) return;
    distance += Math.abs(delta);
    if (mode !== WheelEvent.DOM_DELTA_PIXEL || distance >= (horizontal ? 52 : 40)) {
      consumed = true;
      step(direction);
    }
  }

  node.addEventListener('wheel', wheel, { passive: false });
  return {
    update(next?: (direction: number) => void) {
      if (step === next) return;
      step = next;
      distance = 0;
      consumed = false;
    },
    destroy() { node.removeEventListener('wheel', wheel); }
  };
}
