const FRAME_MS = 32; // 512 input samples at Silero's 16 kHz.
export const SPEECH_PAUSE_MS = 1500;
const INITIAL_SILENCE_MS = 8000;

/** Elapsed audio, rather than UI timers, defines both deadlines. Queued frames
 * from a cold model start can be classified in order without losing short words. */
export class SpeechEndpoint {
  private elapsed = 0;
  private positive = 0;
  private silence = 0;
  private finished = false;
  heard = false;

  get progress() { return this.heard ? Math.min(1, this.silence / SPEECH_PAUSE_MS) : 0; }

  push(probability: number): 'send' | 'discard' | undefined {
    if (this.finished) return;
    this.elapsed += FRAME_MS;
    if (!this.heard) {
      if (probability >= 0.5) this.positive += FRAME_MS;
      else if (probability < 0.3) this.positive = 0;
      this.heard = this.positive >= 96;
      if (!this.heard && this.elapsed >= INITIAL_SILENCE_MS &&
        (this.positive === 0 || this.elapsed >= INITIAL_SILENCE_MS + 96)) {
        this.finished = true;
        return 'discard';
      }
    } else {
      this.silence = probability < 0.35 ? this.silence + FRAME_MS : 0;
      if (this.silence >= SPEECH_PAUSE_MS) {
        this.finished = true;
        return 'send';
      }
    }
  }
}
