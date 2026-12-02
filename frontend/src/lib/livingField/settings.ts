// Toolcraft Studio's Living Field preset, with the six colours from the Dashbo reference.
// The upstream contour engine and grain asset are distributed under the MIT license.
export const defaults = {
  count: 6500, cluster: 100, wave: 45, attraction: 70, reconnect: 55, turbulence: 24,
  size: 2.7, depth: 45, speed: 0.12, seed: 42, brightness: 96, palette: 'custom',
  rippleStrength: 45, rippleRadius: 160, grain: 78, grainSize: 1.2, compositionSize: 170
};
export const palette = ['#FAFAFA', '#2593F8', '#9D09D3', '#900E0E', '#292C34', '#B7BDC6'];
export const customColorTargets = palette.map((_, i) => `field.color${i + 1}`);
export function fieldColors(values: Readonly<Record<string, unknown>>) {
  return customColorTargets.map((key, index) => String(values[key] ?? palette[index]));
}
