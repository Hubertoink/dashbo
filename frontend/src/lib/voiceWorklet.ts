const installed = new WeakMap<AudioContext, Promise<void>>();

/** Both local listeners use the bundled mono, 16 kHz resampler on the same context. */
export function installVoiceWorklet(context: AudioContext) {
  let pending = installed.get(context);
  if (!pending) {
    pending = context.audioWorklet.addModule('/voice-vad/vad.worklet.bundle.min.js').catch(error => {
      installed.delete(context);
      throw error;
    });
    installed.set(context, pending);
  }
  return pending;
}
