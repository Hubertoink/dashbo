import type { Model } from '@ricky0123/vad-web/dist/models/common';
import { SpeechEndpoint } from './speechEndpoint';
import { installVoiceWorklet } from './voiceWorklet';
import type { VoicePcmCapture } from './wakeWord';

const assets = '/voice-vad/';

async function loadModel(signal: AbortSignal) {
  const [ort, { Silero }] = await Promise.all([
    import('onnxruntime-web/wasm'), import('@ricky0123/vad-web/dist/models/silero')
  ]);
  signal.throwIfAborted();
  ort.env.wasm.numThreads = 1;
  ort.env.wasm.proxy = false;
  ort.env.wasm.wasmPaths = new URL(assets, window.location.href).href;
  return Silero.new(ort, async () => {
    const response = await fetch(assets + 'silero_vad_v5.onnx', {signal});
    if (!response.ok) throw new Error('Das lokale Sprachmodell konnte nicht geladen werden.');
    return response.arrayBuffer();
  });
}

type Callbacks = {
  progress: (fraction: number) => void;
  end: (result: 'send' | 'discard') => void;
  unavailable: () => void;
};

/** The recorder owns the microphone stream. This branch only reads that same input
 * and has zero outputs, so microphone samples never route to the speakers. */
export function monitorSpeech(context: AudioContext, source: MediaStreamAudioSourceNode, callbacks: Callbacks,
  capture?: Pick<VoicePcmCapture, 'pendingSpeech' | 'onFrame'>) {
  const endpoint = new SpeechEndpoint();
  const abort = new AbortController();
  const queue: Float32Array[] = [];
  let node: AudioWorkletNode | undefined;
  let attached = false;
  let model: Model | undefined;
  let processing = false;
  let stopped = false;
  let lastFrame = performance.now();
  let lastProgress = 0;
  let watchdog: ReturnType<typeof setInterval>;
  let unsubscribe: (()=>void) | undefined;

  function releaseModel() {
    if (model) void model.release().catch(() => {});
    model = undefined;
  }
  function stop() {
    if (stopped) return;
    stopped = true;
    clearInterval(watchdog);
    abort.abort();
    unsubscribe?.();
    queue.length = 0;
    if (node) {
      if (attached) source.disconnect(node);
      node.port.onmessage = node.onprocessorerror = null;
      node.port.postMessage('SPEECH_STOP');
      node.port.close();
      node.disconnect();
    }
    if (!processing) releaseModel();
  }
  function failed() {
    if (stopped) return;
    stop();
    callbacks.unavailable();
  }
  async function process() {
    if (stopped || processing || !model) return;
    processing = true;
    try {
      while (queue.length && !stopped) {
        const {isSpeech} = await model.process(queue.shift()!);
        if (stopped) break;
        if (!Number.isFinite(isSpeech)) throw new Error('Ungültiges Sprachsignal.');
        lastFrame = performance.now();
        const result = endpoint.push(isSpeech);
        if (endpoint.progress !== lastProgress) {
          lastProgress = endpoint.progress;
          callbacks.progress(lastProgress);
        }
        if (result) { stop(); callbacks.end(result); }
      }
    } catch { failed(); }
    finally { processing = false; if (stopped) releaseModel(); }
  }
  function enqueue(frame: Float32Array) {
    if (stopped) return;
    // Limit buffering to eight seconds even if the classifier or device fails.
    if (queue.length >= 250) { failed(); return; }
    queue.push(frame);
    void process();
  }
  async function connect() {
    if (capture) {
      // Include command audio that arrived while native recognition was in
      // flight, then keep reading from that very same resampler without a gap.
      const receive = (pcm: Int16Array) => enqueue(Float32Array.from(pcm, sample => sample / 32768));
      capture.pendingSpeech.forEach(receive);
      unsubscribe = capture.onFrame(receive);
      return;
    }
    await installVoiceWorklet(context);
    if (stopped) return;
    node = new AudioWorkletNode(context, 'vad-helper-worklet', {
      numberOfInputs: 1, numberOfOutputs: 0, channelCount: 1, channelCountMode:'explicit',
      processorOptions: {frameSamples:512}
    });
    node.onprocessorerror = failed;
    node.port.onmessage = event => {
      if (stopped || event.data?.message !== 'AUDIO_FRAME') return;
      enqueue(new Float32Array(event.data.data));
    };
    source.connect(node);
    attached = true;
  }
  // A classifier that stops delivering frames must never infer a pause from a stalled clock.
  watchdog = setInterval(() => { if (performance.now() - lastFrame > (model ? 1800 : 6000)) failed(); }, 500);
  void loadModel(abort.signal).then(result => {
    model = result;
    if (stopped) releaseModel();
    else { lastFrame = performance.now(); void process(); }
  }).catch(failed);
  return {ready: connect().catch(failed), stop, get heard() { return endpoint.heard; }};
}
