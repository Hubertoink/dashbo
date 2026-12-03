import { browser } from '$app/environment';
import { fetchSettings, getStoredToken } from '$lib/api';
import { DEFAULT_BACKGROUND } from '$lib/planner/preferences';
import type { PageLoad } from './$types';

// Keep the bundled fallback for this app session. Widget assets live in subfolders.
const bundledPhotos = Object.keys(import.meta.glob('/static/*.{jpg,jpeg,png,webp}'))
  .map(path => path.slice('/static'.length));
let sessionPhoto: string;

export const load: PageLoad = async () => {
  if (!browser || !getStoredToken()) return { settings: null, fallback: '' };
  sessionPhoto ??= bundledPhotos[Math.floor(Math.random() * bundledPhotos.length)] ?? DEFAULT_BACKGROUND;
  const settings = await fetchSettings().catch(() => null);
  return { settings, fallback: sessionPhoto };
};
