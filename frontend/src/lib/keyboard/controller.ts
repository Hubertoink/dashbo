import SimpleKeyboard from 'simple-keyboard';
import { get } from 'svelte/store';
import { makeLayout } from './layout';
import { attachKeyboardPosition } from './position';
import { acceptsMedia, predict, predictionContext } from './predictions';
import { createTimePad } from './timePad';
import { initKeyboardPreferences, keyboardPreferences } from './preferences';
import './keyboard.css';
import './key-features.css';

type Field = HTMLInputElement | HTMLTextAreaElement;
const textTypes = new Set(['text', 'search', 'password', 'url', 'email', 'tel', 'number', 'time']);

function editable(element: EventTarget | null): element is Field {
  return (element instanceof HTMLTextAreaElement || element instanceof HTMLInputElement && textTypes.has(element.type))
    && !element.disabled && !element.readOnly && !element.closest('[inert]');
}

function pointedField(target: EventTarget | null) {
  if (editable(target)) return target;
  if (!(target instanceof Element)) return null;
  const control = target.closest('label')?.control;
  return editable(control || null) ? control as Field : null;
}

export function initTouchKeyboard() {
  const stopPreferences = initKeyboardPreferences();
  let prefs = get(keyboardPreferences);
  const dock = document.createElement('div');
  dock.className = 'dashbo-keyboard-dock';
  dock.setAttribute('role', 'group');
  dock.setAttribute('aria-label', 'Bildschirmtastatur');
  dock.setAttribute('popover', 'manual');
  const keys = document.createElement('div');
  keys.className = 'dashbo-touch-keys';
  const suggestions = document.createElement('div');
  suggestions.className = 'dashbo-key-predictions';
  suggestions.setAttribute('role', 'group');
  suggestions.setAttribute('aria-label', 'Wortvorschläge');
  const clock = createTimePad();
  dock.append(suggestions, clock.panel, keys);
  const position = attachKeyboardPosition(dock);
  let keyboard: SimpleKeyboard | undefined;
  let field: Field | null = null;
  let dialog: HTMLDialogElement | null = null;
  let prepared: Field | null = null;
  let originalMode: string | null = null;
  let outsidePointer = false;
  let keymap = makeLayout(prefs.language);
  let layer: keyof typeof keymap.layout = 'default';
  let caps = false;
  let lastShift = -Infinity;
  let holdTimer: ReturnType<typeof setTimeout>;
  let repeated = false;
  let openFrame = 0;
  let suggestedWords = '';

  function updateSuggestions() {
    const items = field ? predict(field, prefs.language) : [];
    const words = items.map(item => item.word).join(' ');
    if (suggestedWords === words) return;
    suggestedWords = words;
    suggestions.replaceChildren(...items.map(item => {
      const button = document.createElement('button');
      button.textContent = item.word;
      button.type = 'button';
      button.tabIndex = -1;
      return button;
    }));
  }

  suggestions.addEventListener('pointerdown', event => event.preventDefault());
  suggestions.addEventListener('click', event => {
    if (!field || document.activeElement !== field || !(event.target instanceof HTMLButtonElement)) return;
    const word = event.target.textContent;
    const item = predict(field, prefs.language).find(candidate => candidate.word === word);
    if (!item) return;
    const nextChar = field.value[item.end];
    const followingSpace = nextChar === ' ';
    field.setSelectionRange(item.start, item.end + (followingSpace ? 1 : 0));
    document.execCommand('insertText', false, item.word + (!nextChar || followingSpace ? ' ' : ''));
    updateSuggestions();
  });

  function restoreMode() {
    if (prepared && prepared.getAttribute('inputmode') === 'none') {
      if (originalMode === null) prepared.removeAttribute('inputmode');
      else prepared.setAttribute('inputmode', originalMode);
    }
    prepared = null;
  }

  function prepare(target: Field) {
    if (prepared === target) return;
    restoreMode();
    prepared = target;
    originalMode = target.getAttribute('inputmode');
    target.setAttribute('inputmode', 'none');
  }

  function hide(cancelTime = false) {
    clearTimeout(holdTimer);
    cancelAnimationFrame(openFrame);
    clock.close(cancelTime);
    field = null;
    position.hide();
    dialog = null;
    restoreMode();
  }

  function setLayer(name: typeof layer) {
    const changed = name !== layer;
    layer = name;
    dock.dataset.shift = caps && name === 'shift' ? 'locked' : name === 'shift' ? 'once' : 'off';
    if (changed) keyboard?.setOptions({ layoutName: name });
  }

  function sentenceLayer() {
    if (!field || !predictionContext(field) || field.type === 'search' || field.selectionStart === null) return 'default';
    const before = field.value.slice(0, field.selectionStart);
    return !before || /[.!?]\s+$|\n$/.test(before) ? 'shift' : 'default';
  }

  function next() {
    if (!field) return;
    const scope = field.form || dialog || document;
    const fields = [...scope.querySelectorAll<HTMLElement>('input, textarea')]
      .filter(el => (editable(el) || el.matches('input[type=date]:enabled:not([readonly])')) &&
        !el.closest('[inert]') && el.tabIndex >= 0 && el.checkVisibility() && el.getClientRects().length);
    const target = fields[fields.indexOf(field) + 1];
    if (target && editable(target)) { prepare(target); target.focus(); open(target); }
    else { hide(); target?.focus(); }
  }

  function press(key: string) {
    if (!field || field !== document.activeElement || !editable(field)) { hide(); return; }
    if (key === '{dismiss}') { hide(); return; }
    if (key === '{acceptTime}') { clock.close(); next(); return; }
    if (key === '{media}' && acceptsMedia(field)) {
      const detail = {field, start: field.selectionStart, end: field.selectionEnd};
      hide();
      window.dispatchEvent(new CustomEvent('dashbo:open-media', {detail}));
      return;
    }
    if (key === '{advance}') { next(); return; }
    if (layer === 'time') { clock.press(key, keymap.values.get(key)); return; }
    if (key === '{shift}') {
      const now = performance.now();
      const lock = !caps && now - lastShift < 320;
      lastShift = caps || lock ? -Infinity : now;
      caps = lock;
      setLayer(lock || layer !== 'shift' ? 'shift' : 'default');
      return;
    }
    lastShift = -Infinity;
    if (key === '{symbols}' || key === '{symbols2}' || key === '{letters}') {
      caps = false;
      setLayer(key === '{letters}' ? sentenceLayer() : key === '{symbols}' ? 'symbols' : 'symbols2');
      return;
    }
    if (key === '{return}' && !(field instanceof HTMLTextAreaElement)) {
      const current = field;
      if (!current.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', bubbles: true, cancelable: true }))) return;
      if (current.form) {
        const submit = [...current.form.elements].find(el => (el instanceof HTMLButtonElement || el instanceof HTMLInputElement) && el.type === 'submit') as HTMLButtonElement | HTMLInputElement | undefined;
        if (!submit?.disabled) current.form.requestSubmit(submit);
      } else next();
      return;
    }
    const value = key === '{gap}' ? ' ' : key === '{return}' ? '\n' : keymap.values.get(key);
    // Chromium's native editing commands preserve the selection and undo stack, including in
    // email and password inputs where programmatic selection APIs can be restricted.
    if (key === '{erase}') document.execCommand('delete');
    else if (value !== undefined) document.execCommand('insertText', false, value);
    if (!caps && (layer === 'default' || layer === 'shift')) setLayer(sentenceLayer());
  }

  function open(target: Field) {
    if (target !== document.activeElement || !target.isConnected || !prefs.enabled) return;
    const owner = target.closest('dialog[open]');
    if (field === target && dock.isConnected && owner === dialog) return;
    hide();
    prepare(target);
    field = target;
    dialog = owner instanceof HTMLDialogElement ? owner : null;
    const time = target instanceof HTMLInputElement && target.type === 'time';
    caps = false;
    lastShift = -Infinity;
    layer = time ? 'time' : (target instanceof HTMLInputElement && ['number', 'tel'].includes(target.type))
      || originalMode === 'decimal' || originalMode === 'numeric' ? 'symbols' : sentenceLayer();
    dock.dataset.shift = layer === 'shift' ? 'once' : 'off';
    dock.dataset.size = prefs.size;
    clock.panel.hidden = !time;
    dock.dataset.kind = time ? 'time' : 'text';
    suggestions.hidden = !predictionContext(target);
    if (time) clock.open(target);
    updateSuggestions();
    const excluded = acceptsMedia(target) ? [] : ['{media}'];
    const excludeFromLayout = { default: excluded, shift: excluded, symbols: excluded, symbols2: excluded };
    position.show(dialog, target);
    if (!keyboard) {
      keyboard = new SimpleKeyboard(keys, {
        layout: keymap.layout, layoutName: layer, display: keymap.display, onKeyPress: press, excludeFromLayout,
        // Run the action on click (after release). Removing a dock on pointerdown can
        // deliver a touch's subsequent click to the form button underneath it.
        useMouseEvents: true, useButtonTag: true, disableCaretPositioning: true, disableButtonHold: true,
        preventMouseDownDefault: true, preventMouseUpDefault: true,
        buttonAttributes: [...keymap.buttonAttributes, { attribute: 'tabindex', value: '-1' }, {attribute: 'type', value: 'button'}],
        theme: 'dashbo-keyboard'
      });
    } else keyboard.setOptions({layoutName: layer, layout: keymap.layout, display: keymap.display, excludeFromLayout});
  }

  function stopRepeat() { clearTimeout(holdTimer); }
  keys.addEventListener('pointerdown', event => {
    stopRepeat();
    repeated = false;
    if (event.button !== 0 || !(event.target instanceof Element) || !event.target.closest('[data-skbtn="{erase}"]')) return;
    function repeat() {
      if (!field || !dock.isConnected || dock.inert) return;
      repeated = true;
      press('{erase}');
      holdTimer = setTimeout(repeat, 60);
    }
    holdTimer = setTimeout(repeat, 420);
  });
  keys.addEventListener('mouseup', event => {
    if (repeated) {
      event.stopImmediatePropagation();
      event.preventDefault();
    }
  }, true);
  window.addEventListener('pointerup', stopRepeat, true);
  window.addEventListener('pointercancel', stopRepeat, true);
  function pointerDown(event: PointerEvent) {
    if (dock.contains(event.target as Node)) return;
    const target = pointedField(event.target);
    outsidePointer = !target;
    if (!prefs.enabled || event.button !== 0 || !target || (!prefs.mouse && event.pointerType === 'mouse')) {
      if (target && field) hide();
      return;
    }
    prepare(target); // Apply before the browser focuses the field and requests the native OS keyboard.
    if (target instanceof HTMLInputElement && target.type === 'time') {
      event.preventDefault();
      target.focus({preventScroll: true});
      open(target);
      return;
    }
    cancelAnimationFrame(openFrame);
    openFrame = requestAnimationFrame(() => {
      if (document.activeElement === target && prepared === target) open(target);
    });
  }
  function focusIn(event: FocusEvent) {
    if (prepared && event.target === prepared) {
      const target = prepared;
      cancelAnimationFrame(openFrame);
      openFrame = requestAnimationFrame(() => { if (prepared === target) open(target); });
    } else if (field && !outsidePointer && !dock.contains(event.target as Node)) hide();
  }
  function gateTimePicker(event: MouseEvent) {
    if (prepared instanceof HTMLInputElement && prepared.type === 'time' && pointedField(event.target) === prepared) event.preventDefault();
    // Let a submit button or a different control see the completed time before its own handler.
    if (field instanceof HTMLInputElement && field.type === 'time' && outsidePointer && !dock.contains(event.target as Node)) clock.close();
  }
  function click(event: MouseEvent) {
    if (!outsidePointer || dock.contains(event.target as Node)) return;
    outsidePointer = false;
    if (prepared && !pointedField(event.target)) hide();
  }
  function keyDown(event: KeyboardEvent) {
    if (!event.isTrusted) return;
    outsidePointer = false;
    if (!field && !prepared) return;
    if (event.key === 'Escape') { event.preventDefault(); event.stopImmediatePropagation(); }
    hide(event.key === 'Escape');
  }
  const observed = new MutationObserver(() => {
    if ((field && (!editable(field) || !field.isConnected || (dialog && !dialog.open))) || (prepared && !prepared.isConnected)) hide();
  });
  observed.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['open', 'disabled', 'readonly', 'type'] });
  const unsubscribe = keyboardPreferences.subscribe(value => {
    if (value.language !== prefs.language) keymap = makeLayout(value.language);
    prefs = value;
    if (field || prepared) hide();
  });
  document.addEventListener('pointerdown', pointerDown, true);
  document.addEventListener('focusin', focusIn, true);
  document.addEventListener('click', click);
  document.addEventListener('click', gateTimePicker, true);
  document.addEventListener('selectionchange', updateSuggestions);
  document.addEventListener('input', updateSuggestions);
  document.addEventListener('keydown', keyDown, true);
  function resume(event: Event) {
    const target = (event as CustomEvent<Field>).detail;
    if (editable(target)) {
      outsidePointer = false;
      open(target);
    }
  }
  window.addEventListener('dashbo:resume-keyboard', resume);
  const blur = () => hide();
  window.addEventListener('blur', blur);
  return () => {
    window.removeEventListener('pointerup', stopRepeat, true);
    window.removeEventListener('pointercancel', stopRepeat, true);
    document.removeEventListener('pointerdown', pointerDown, true);
    document.removeEventListener('focusin', focusIn, true);
    document.removeEventListener('click', click);
    document.removeEventListener('keydown', keyDown, true);
    document.removeEventListener('click', gateTimePicker, true);
    document.removeEventListener('selectionchange', updateSuggestions);
    document.removeEventListener('input', updateSuggestions);
    window.removeEventListener('blur', blur);
    window.removeEventListener('dashbo:resume-keyboard', resume);
    observed.disconnect(); unsubscribe(); stopPreferences();
    hide(); position.destroy(); keyboard?.destroy();
  };
}
