import { writable } from 'svelte/store';

export const DEFAULT_ACCENT = '#188369';
const storageKey = 'dashbo_dashboard_accent';
const selected = writable(DEFAULT_ACCENT);
export const accent = { subscribe: selected.subscribe };

function isColor(value: string | null): value is string {
  return value !== null && /^#[0-9a-f]{6}$/i.test(value);
}

// Use the higher-contrast of black and white for text on any chosen button color.
export function accentInk(hex: string) {
  const [r, g, b] = [1, 3, 5].map(i => {
    const channel = parseInt(hex.slice(i, i + 2), 16) / 255;
    return channel <= .04045 ? channel / 12.92 : ((channel + .055) / 1.055) ** 2.4;
  });
  return .2126 * r + .7152 * g + .0722 * b > .17913 ? '#000000' : '#ffffff';
}

function apply(color: string | null) {
  const hex = isColor(color) ? color.toLowerCase() : DEFAULT_ACCENT;
  const style = document.documentElement.style;
  style.setProperty('--dashbo-accent', hex);
  style.setProperty('--dashbo-accent-ink', accentInk(hex));
  selected.set(hex);
}

export function chooseAccent(color: string) {
  if (!isColor(color)) return;
  localStorage.setItem(storageKey, color.toLowerCase());
  apply(color);
}

export function initAccent() {
  try { apply(localStorage.getItem(storageKey)); } catch { apply(DEFAULT_ACCENT); }
  const changed = (event: StorageEvent) => {
    if (event.storageArea === localStorage && (event.key === storageKey || event.key === null)) apply(event.newValue);
  };
  window.addEventListener('storage', changed);
  return () => window.removeEventListener('storage', changed);
}
