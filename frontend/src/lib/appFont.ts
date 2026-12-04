import { fetchSettings, getStoredToken, setClockStyle } from './api';
import { normalizeClockStyle, type ClockStyle } from './clockStyle';

let revision = 0;

export async function saveAppFont(style: ClockStyle) {
  const session = getStoredToken();
  await setClockStyle(style);
  if (session === getStoredToken()) {
    ++revision;
    document.documentElement.dataset.appFont = style;
  }
}

export function initAppFont() {
  const load = async () => {
    const request = ++revision;
    const session = getStoredToken();
    delete document.documentElement.dataset.appFont;
    if (!session) return;
    try {
      const settings = await fetchSettings();
      if (request === revision && session === getStoredToken()) {
        document.documentElement.dataset.appFont = normalizeClockStyle(settings.clockStyle);
      }
    } catch { /* Keep the system font while the profile is unavailable. */ }
  };
  const storageChanged = (event: StorageEvent) => {
    if (event.key === 'dashbo_token' || event.key === null) void load();
  };
  void load();
  window.addEventListener('dashbo:session-changed', load);
  window.addEventListener('storage', storageChanged);
  return () => {
    ++revision;
    window.removeEventListener('dashbo:session-changed', load);
    window.removeEventListener('storage', storageChanged);
  };
}
