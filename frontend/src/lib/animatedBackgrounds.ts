export const animatedBackgrounds = [
  { id: 'alpenwolken', label: 'Alpenwolken', poster: '/hintergruende/alpenwolken.jpg', video: '/hintergruende/alpenwolken.mp4' },
  { id: 'morgennebel', label: 'Morgennebel', poster: '/hintergruende/morgennebel.jpg', video: '/hintergruende/morgennebel.mp4' },
  { id: 'bahnuebergang', label: 'Bahnübergang', poster: '/hintergruende/bahnuebergang.jpg', video: '/hintergruende/bahnuebergang.mp4' },
  { id: 'waldnebel', label: 'Waldnebel', poster: '/hintergruende/waldnebel.jpg', video: '/hintergruende/waldnebel.mp4' },
  { id: 'wasserfall', label: 'Wasserfall', poster: '/hintergruende/wasserfall.jpg', video: '/hintergruende/wasserfall.mp4' }
] as const;

export type AnimatedBackground = typeof animatedBackgrounds[number];
export type BackgroundMotif = AnimatedBackground['id'];

// Keep the sun in frame on portrait displays and in the wide settings preview.
export function motifFocus(motif?: AnimatedBackground) {
  return motif?.id === 'morgennebel' ? { x: 0.62, y: 0.27 } : { x: 0.5, y: 0.5 };
}

export function selectedMotif(id?: string): AnimatedBackground {
  return animatedBackgrounds.find(motif => motif.id === id) ?? animatedBackgrounds[0];
}

// Imported wallpapers use the still poster as their normal background ID.
export function wallpaperAnimation(poster: string): string {
  return poster.endsWith('.live.jpg') ? poster.slice(0, -3) + 'webp' : '';
}
