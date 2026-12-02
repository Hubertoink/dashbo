import { writable } from 'svelte/store';

// Only the momentary loudness leaves the assistant's existing audio graph.
export const fieldVoiceLevel = writable(0);
export function updateFieldVoiceLevel(samples: Float32Array) {
  let squares = 0;
  for (const sample of samples) squares += sample * sample;
  const rms = Math.sqrt(squares / samples.length);
  fieldVoiceLevel.set(Math.min(1, Math.max(0, (rms - 0.003) * 5)));
}
