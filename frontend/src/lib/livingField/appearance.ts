import { palette } from './settings';

export type FieldAppearance = { overlay: boolean; opacity: number; speed: number; base: string; colors: string[] };
export const speedRange = { min: 0.25, max: 4, step: 0.25 };
const hex = (value: unknown, fallback: string) => typeof value === 'string' && /^#[\da-f]{6}$/i.test(value) ? value.toUpperCase() : fallback;

export function fieldAppearance(raw?: Partial<FieldAppearance> | null): FieldAppearance {
  return {
    overlay: raw?.overlay === true,
    speed: typeof raw?.speed === 'number' && Number.isFinite(raw.speed)
      ? Math.min(speedRange.max, Math.max(speedRange.min, raw.speed)) : 1,
    opacity: Number.isInteger(raw?.opacity) ? Math.min(100, Math.max(0, raw!.opacity!)) : 100,
    base: hex(raw?.base, '#E6E8E8'),
    colors: palette.map((color,i) => hex(raw?.colors?.[i], color))
  };
}

export function fieldTextTone(color: string): 'dark'|'light' {
  const [r,g,b] = [1,3,5].map(i=>parseInt(color.slice(i,i+2),16)/255);
  return .2126*r + .7152*g + .0722*b >= .62 ? 'dark' : 'light';
}
