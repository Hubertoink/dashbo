export type ClockStyle = 'modern' | 'elegant' | 'serif' | 'mono';

export const CLOCK_STYLE_OPTIONS: Array<{ id: ClockStyle; label: string }> = [
  {
    id: 'modern',
    label: 'Modern'
  },
  {
    id: 'elegant',
    label: 'Elegant'
  },
  {
    id: 'serif',
    label: 'Serif'
  },
  {
    id: 'mono',
    label: 'Mono'
  }
];

export function normalizeClockStyle(value: unknown): ClockStyle {
  const v = typeof value === 'string' ? value.trim().toLowerCase() : '';
  // Backwards mapping from previous experimental styles
  if (v === 'soft') return 'elegant';
  if (v === 'bold') return 'modern';

  if (v === 'modern' || v === 'elegant' || v === 'serif' || v === 'mono') return v;
  return 'modern';
}
