import { invoke } from '@tauri-apps/api/core';
import { writable, get } from 'svelte/store';
import { isDesktop } from './desktop';

export const neutralCaption = 0x18181b;
export const captionColor = writable(neutralCaption);
export const isWindowsDesktop = () => isDesktop() && /^Win/i.test(navigator.platform);

export function tintCaption(rgb: number, tint: number) {
  const blend = (channel: number) => Math.round(channel * (1 - Math.abs(tint)) + 255 * Math.max(0, tint));
  return blend(rgb >> 16) * 65536 + blend((rgb >> 8) & 255) * 256 + blend(rgb & 255);
}

export function initWindowsCaption() {
  if (!isWindowsDesktop()) return;
  const contrast = window.matchMedia('(forced-colors: active)');
  const apply = (rgb: number) => {
    void invoke('set_caption_color', {rgb:contrast.matches ? null : rgb}).catch(console.warn);
  };
  const unsubscribe = captionColor.subscribe(apply);
  const contrastChanged = () => apply(get(captionColor));
  contrast.addEventListener('change', contrastChanged);
  return () => {
    unsubscribe();
    contrast.removeEventListener('change', contrastChanged);
  };
}
