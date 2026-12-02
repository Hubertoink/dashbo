import { writable, get } from 'svelte/store';
import { isDesktop } from '$lib/desktop';

export interface KeyboardPreferences {
  enabled: boolean;
  mouse: boolean;
  language: 'de' | 'en';
  size: 'compact' | 'normal' | 'large';
}

const key = 'dashbo_touch_keyboard_v1';
const defaults: KeyboardPreferences = { enabled: false, mouse: false, language: 'de', size: 'normal' };
const store = writable(defaults);
export const keyboardPreferences = { subscribe: store.subscribe };

function read() {
  let prefs: Partial<KeyboardPreferences> = {};
  try { prefs = JSON.parse(localStorage.getItem(key) || '{}') || {}; } catch { /* Device storage may be unavailable. */ }
  store.set({
    enabled: typeof prefs.enabled === 'boolean' ? prefs.enabled : isDesktop(),
    mouse: prefs.mouse === true,
    language: prefs.language === 'en' ? 'en' : 'de',
    size: prefs.size === 'compact' || prefs.size === 'large' ? prefs.size : 'normal'
  });
}

export function initKeyboardPreferences() {
  read();
  const changed = (event: StorageEvent) => { if (!event.key || event.key === key) read(); };
  window.addEventListener('storage', changed);
  return () => window.removeEventListener('storage', changed);
}

export function chooseKeyboard(patch: Partial<KeyboardPreferences>) {
  const updated = {...get(store), ...patch};
  localStorage.setItem(key, JSON.stringify(updated));
  store.set(updated);
}
