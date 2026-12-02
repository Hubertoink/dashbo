// The dock and the sheet follow the same animated height. Its final value is
// measured from the real key layout, including suggestions and the time pad.
export function attachKeyboardPosition(dock: HTMLElement) {
  const root = document.documentElement;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
  const nativePopover = typeof dock.showPopover === 'function';
  let owner: HTMLDialogElement | null = null;
  let field: HTMLElement | null = null;
  let scroller: HTMLElement | null = null;
  let frame = 0;
  let desiredHeight = 0;

  function scrollParent(input: HTMLElement) {
    for (let parent = input.parentElement; parent; parent = parent.parentElement) {
      if (/^(auto|scroll|overlay)$/.test(getComputedStyle(parent).overflowY)) return parent;
    }
    return document.scrollingElement as HTMLElement | null;
  }

  function keepFieldVisible(keyboardTop: number) {
    if (!field || !scroller || !field.isConnected) return;
    const rect = field.getBoundingClientRect();
    const viewport = scroller === document.scrollingElement ? null : scroller.getBoundingClientRect();
    const top = Math.max(0, viewport?.top ?? 0) + 6;
    const bottom = Math.min(keyboardTop, viewport?.bottom ?? innerHeight) - 6;
    if (bottom <= top) return;
    const delta = rect.top < top || rect.height > bottom - top ? rect.top - top : Math.max(0, rect.bottom - bottom);
    if (Math.abs(delta) >= 1) scroller.scrollBy({top: delta, behavior: 'instant'});
  }

  function detach() {
    cancelAnimationFrame(frame);
    frame = 0;
    if (nativePopover && dock.matches(':popover-open')) dock.hidePopover();
    dock.remove();
    owner?.removeAttribute('data-touch-keyboard-open');
    owner = null;
    delete root.dataset.dashboTyping;
    delete root.dataset.keyboardClosing;
    root.style.removeProperty('--touch-keyboard-height');
    desiredHeight = 0;
  }

  function layout() {
    frame = 0;
    if (!dock.isConnected) { detach(); return; }
    if (field) {
      const height = dock.offsetHeight;
      if (height !== desiredHeight) {
        desiredHeight = height;
        root.style.setProperty('--touch-keyboard-height', height + 'px');
      }
    }
    const top = dock.getBoundingClientRect().top;
    keepFieldVisible(top);
    const lift = parseFloat(getComputedStyle(dock).getPropertyValue('--touch-keyboard-height')) || 0;
    if (Math.abs(lift - desiredHeight) > .2 && !reduced.matches) {
      frame = requestAnimationFrame(layout);
    } else if (!field) detach();
  }

  function reveal() {
    if (!frame && dock.isConnected) frame = requestAnimationFrame(layout);
  }

  function show(dialog: HTMLDialogElement | null, input: HTMLElement) {
    if (owner !== dialog) owner?.removeAttribute('data-touch-keyboard-open');
    owner = dialog;
    field = input;
    scroller = scrollParent(input);
    const parent = dialog || document.body;
    if (dock.parentElement !== parent) parent.append(dock);
    dock.inert = false;
    dock.removeAttribute('aria-hidden');
    delete root.dataset.keyboardClosing;
    root.dataset.dashboTyping = dialog ? 'dialog' : 'page';
    dialog?.setAttribute('data-touch-keyboard-open', '');
    if (nativePopover && !dock.matches(':popover-open')) dock.showPopover();
    reveal();
  }

  function hide() {
    field = scroller = null;
    if (!dock.isConnected || document.hidden || (owner && !owner.open)) {
      detach();
      return;
    }
    if (reduced.matches) {
      // Changing fields closes the old editor and opens the new one in the
      // same turn. Preserve its size and popover during that handoff.
      queueMicrotask(() => { if (!field) detach(); });
      return;
    }
    dock.inert = true;
    dock.setAttribute('aria-hidden', 'true');
    root.dataset.keyboardClosing = '';
    desiredHeight = 0;
    root.style.setProperty('--touch-keyboard-height', '0px');
    reveal();
  }

  const resize = new ResizeObserver(reveal);
  resize.observe(dock, {box: 'border-box'});
  window.addEventListener('resize', reveal);
  return {
    show, hide, reveal,
    destroy() {
      window.removeEventListener('resize', reveal);
      resize.disconnect();
      field = scroller = null;
      detach();
    }
  };
}
