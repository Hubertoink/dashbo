const sampleRate = 16000;

export function quantize(frame: Float32Array): Int16Array {
  return Int16Array.from(frame, value => Math.round(Math.max(-1, Math.min(1, value)) * (value < 0 ? 32768 : 32767)));
}

function pcmBytes(samples: Int16Array) {
  const bytes = new Uint8Array(samples.length * 2);
  const view = new DataView(bytes.buffer);
  for (let i = 0; i < samples.length; i++) view.setInt16(i * 2, samples[i], true);
  return bytes;
}

export function encodePcm(samples: Int16Array) {
  const bytes = pcmBytes(samples);
  let binary = '';
  for (let i = 0; i < bytes.length; i += 8192) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 8192));
  }
  return btoa(binary);
}

export function joinFrames(frames: Int16Array[]) {
  const samples = new Int16Array(frames.reduce((count, frame) => count + frame.length, 0));
  let offset = 0;
  for (const frame of frames) {
    samples.set(frame, offset);
    offset += frame.length;
  }
  return samples;
}

export function wavRecording(frames: Int16Array[]): Blob {
  const pcm = pcmBytes(joinFrames(frames));
  const header = new DataView(new ArrayBuffer(44));
  function tag(offset: number, value: string) {
    for (let i = 0; i < value.length; i++) header.setUint8(offset + i, value.charCodeAt(i));
  }
  tag(0, 'RIFF');
  header.setUint32(4, 36 + pcm.length, true);
  tag(8, 'WAVE');
  tag(12, 'fmt ');
  header.setUint32(16, 16, true);
  header.setUint16(20, 1, true);
  header.setUint16(22, 1, true);
  header.setUint32(24, sampleRate, true);
  header.setUint32(28, sampleRate * 2, true);
  header.setUint16(32, 2, true);
  header.setUint16(34, 16, true);
  tag(36, 'data');
  header.setUint32(40, pcm.length, true);
  return new Blob([header.buffer, pcm], {type:'audio/wav'});
}

/** Strip the waiting time around each utterance so the reference describes the word. */
export function trimWakeWordSample(frames: Int16Array[]) {
  const levels = frames.map(frame => Math.sqrt(frame.reduce((sum, value) => sum + value * value, 0) / frame.length));
  const sorted = [...levels].sort((a, b) => a - b);
  const floor = sorted[Math.floor(sorted.length * 0.1)] || 0;
  const threshold = Math.max(75, floor * 2.2, (sorted.at(-1) || 0) * 0.07);
  const voiced = levels.map(level => level > threshold);
  if (voiced.filter(Boolean).length < 5) throw new Error('Das Wort war zu leise oder zu kurz. Sprich „Dashbow“ bitte noch einmal.');
  const start = Math.max(0, voiced.indexOf(true) - 2);
  return joinFrames(frames.slice(start, voiced.lastIndexOf(true) + 3));
}
