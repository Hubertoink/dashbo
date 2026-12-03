export const animatedBackgrounds = [
  { id: 'alpenwolken', label: 'Alpenwolken', poster: '/hintergruende/alpenwolken.jpg', video: '/hintergruende/alpenwolken.mp4' },
  { id: 'morgennebel', label: 'Morgennebel', poster: '/hintergruende/morgennebel.jpg', video: '/hintergruende/morgennebel.mp4' },
  { id: 'bahnuebergang', label: 'Bahnübergang', poster: '/hintergruende/bahnuebergang.jpg', video: '/hintergruende/bahnuebergang.mp4' },
  { id: 'waldnebel', label: 'Waldnebel', poster: '/hintergruende/waldnebel.jpg', video: '/hintergruende/waldnebel.mp4' },
  { id: 'wasserfall', label: 'Wasserfall', poster: '/hintergruende/wasserfall.jpg', video: '/hintergruende/wasserfall.mp4' }
] as const;

export type AnimatedBackground = typeof animatedBackgrounds[number];
export type BackgroundMotif = AnimatedBackground['id'];

export function selectedMotif(id?: string): AnimatedBackground {
  return animatedBackgrounds.find(motif => motif.id === id) ?? animatedBackgrounds[0];
}
