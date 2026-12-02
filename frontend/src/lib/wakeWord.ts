import { desktopRequest } from './desktop';
import { installVoiceWorklet } from './voiceWorklet';
import { encodePcm, joinFrames, quantize, trimWakeWordSample, wavRecording } from './wakeWordAudio';

export type WakeWordStatus = {trained:boolean; phrase:string|null; sampleCount:number};
type Input = {context:AudioContext; source:MediaStreamAudioSourceNode; stream:MediaStream};
export type VoicePcmCapture = Input & {
  signal:AbortSignal;
  pendingSpeech:Int16Array[];
  onFrame:(handler:(pcm:Int16Array)=>void)=>()=>void;
  finish:()=>Blob;
  stop:()=>void;
};

const route = '/desktop/wakeword';
const frameSamples = 512; // 32 ms, from the bundled Silero resampler
const historyFrames = 10;
const maxBatchFrames = 9; // 288 ms, below the native 300 ms limit
const maxPendingFrames = 64; // allow two seconds of scheduling jitter

function request<T>(path: string, method: string, body?: unknown) {
  return desktopRequest<T>(route + path, {method, body: JSON.stringify(body)});
}
export const getWakeWordStatus = () => request<WakeWordStatus>('', 'GET');
export const trainWakeWord = (samples: Int16Array[]) =>
  request<WakeWordStatus>('', 'PUT', {phrase:'Dashbow', samples:samples.map(encodePcm)});
export const deleteWakeWord = () => request<WakeWordStatus>('', 'DELETE');

function asError(reason: unknown) {
  if (reason instanceof DOMException && reason.name === 'NotAllowedError') return new Error('Der Mikrofonzugriff wurde nicht erlaubt.');
  return reason instanceof Error ? reason : new Error(String(reason));
}

/** Audio never goes to the speakers. Stopping this input leaves the context available for TTS. */
async function openInput(signal: AbortSignal, frame: (pcm:Int16Array)=>void, fail: (error:Error)=>void, gestureContext?:AudioContext, existingStream?:MediaStream): Promise<Input> {
  signal.throwIfAborted();
  if (!navigator.mediaDevices?.getUserMedia) throw new Error('Das Mikrofon ist nicht verfügbar.');
  const stream = existingStream ?? await navigator.mediaDevices.getUserMedia({audio:{channelCount:1, echoCancellation:true, noiseSuppression:true}});
  let context: AudioContext | undefined;
  let source: MediaStreamAudioSourceNode | undefined;
  let worklet: AudioWorkletNode | undefined;
  let lastFrame = performance.now();
  let watchdog: ReturnType<typeof setInterval> | undefined;
  let setupTimeout: ReturnType<typeof setTimeout> | undefined;
  let cancelSetup: (()=>void) | undefined;
  function interrupted() { fail(new Error('Das Mikrofon liefert keinen Ton mehr.')); }
  function disconnect() {
    clearInterval(watchdog);
    clearTimeout(setupTimeout);
    cancelSetup?.();
    for (const track of stream.getTracks()) {
      track.removeEventListener('ended', interrupted);
      if (!existingStream) track.stop();
    }
    if (worklet) {
      worklet.port.onmessage = worklet.onprocessorerror = null;
      worklet.port.postMessage('SPEECH_STOP');
      worklet.port.close();
      worklet.disconnect();
      worklet = undefined;
    }
    source?.disconnect();
  }
  signal.addEventListener('abort', disconnect, {once:true});
  try {
    signal.throwIfAborted();
    context = gestureContext ?? new AudioContext();
    const interruptedSetup = new Promise<never>((_, reject) => {
      cancelSetup = () => reject(new DOMException('Aufnahme abgebrochen.', 'AbortError'));
      setupTimeout = setTimeout(() => reject(new Error('Die Audioeingabe konnte nicht starten. Tippe auf das Dashboard und versuche es erneut.')), 5000);
    });
    await Promise.race([Promise.all([context.resume(), installVoiceWorklet(context)]), interruptedSetup]);
    clearTimeout(setupTimeout);
    cancelSetup = undefined;
    signal.throwIfAborted();
    source = context.createMediaStreamSource(stream);
    worklet = new AudioWorkletNode(context, 'vad-helper-worklet', {
      numberOfInputs:1, numberOfOutputs:0, channelCount:1, channelCountMode:'explicit',
      processorOptions:{frameSamples}
    });
    worklet.onprocessorerror = interrupted;
    worklet.port.onmessage = event => {
      if (signal.aborted || event.data?.message !== 'AUDIO_FRAME') return;
      lastFrame = performance.now();
      frame(quantize(new Float32Array(event.data.data)));
    };
    for (const track of stream.getAudioTracks()) track.addEventListener('ended', interrupted, {once:true});
    lastFrame = performance.now();
    watchdog = setInterval(() => { if (performance.now() - lastFrame > 3500) interrupted(); }, 1000);
    source.connect(worklet);
    return {stream, context, source};
  } catch (e) {
    signal.removeEventListener('abort', disconnect);
    disconnect();
    if (!existingStream && context) void context.close().catch(() => {});
    throw e;
  }
}

/** Capture a foreground command on the microphone already granted to the dashboard. */
export async function recordPcmCommand(lifetime:AbortController, context:AudioContext, stream:MediaStream): Promise<VoicePcmCapture> {
  const frames: Int16Array[] = [];
  let listener: ((pcm:Int16Array)=>void) | undefined;
  const stop = () => {
    lifetime.abort();
    frames.length = 0;
    listener = undefined;
  };
  const input = await openInput(lifetime.signal, pcm => {
    if (frames.length >= 1500) { stop(); return; }
    frames.push(pcm);
    listener?.(pcm);
  }, stop, context, stream);
  return {...input, signal:lifetime.signal, pendingSpeech:frames,
    onFrame(handler) {
      listener = handler;
      return () => { if (listener === handler) listener = undefined; };
    },
    finish() {
      try {
        if (lifetime.signal.aborted || !frames.length) throw new Error('Die Aufnahme enthält keinen Ton.');
        return wavRecording(frames);
      } finally { stop(); }
    },
    stop
  };
}

export function recordWakeWordSample(signal: AbortSignal, onRecording?:()=>void): Promise<Int16Array> {
  return new Promise((resolve, reject) => {
    const lifetime = new AbortController();
    const frames: Int16Array[] = [];
    let input: Input | undefined;
    function stop() {
      lifetime.abort();
      signal.removeEventListener('abort', cancel);
      if (input) void input.context.close().catch(() => {});
      frames.length = 0;
    }
    function failed(error: unknown) { stop(); reject(asError(error)); }
    function cancel() { failed(new DOMException('Aufnahme abgebrochen.', 'AbortError')); }
    if (signal.aborted) { cancel(); return; }
    signal.addEventListener('abort', cancel, {once:true});
    void openInput(lifetime.signal, pcm => {
      frames.push(pcm);
      if (frames.length < 75) return; // 2.4 s from microphone readiness
      try { resolve(trimWakeWordSample(frames)); }
      catch (e) { reject(e); }
      stop();
    }, failed).then(opened => {
      input = opened;
      if (lifetime.signal.aborted) void opened.context.close().catch(() => {});
      else onRecording?.();
    }).catch(failed);
  });
}

/** The native session only sees local PCM. After a match the command takes
 * ownership of the same stream and worklet, including frames in flight during IPC. */
export async function listenForWakeWord(signal: AbortSignal, onDetected:(capture:VoicePcmCapture)=>void, onFailure:(err:Error)=>void, gestureContext?:AudioContext) {
  const lifetime = new AbortController();
  const pending: Int16Array[] = [];
  const history: Int16Array[] = [];
  let command: Int16Array[] | undefined;
  let commandFrame: ((pcm:Int16Array)=>void) | undefined;
  let input: Input | undefined;
  let sessionId: string | undefined;
  let processing = false;
  let audioGap = false;
  let requestStarted = 0;
  let handedOff = false;
  let settled!: ()=>void;
  const done = new Promise<void>(resolve => { settled = resolve; });

  function stopSession() {
    if (!sessionId) return;
    void request('/stop', 'POST', {sessionId}).catch(() => {});
    sessionId = undefined;
  }
  async function startSession() {
    ({sessionId} = await request<{sessionId:string}>('/start', 'POST', {}));
    if (lifetime.signal.aborted) stopSession();
  }
  function stop() {
    signal.removeEventListener('abort', stop);
    lifetime.abort();
    pending.length = history.length = 0;
    command = undefined;
    commandFrame = undefined;
    stopSession();
    if (!handedOff) void (input?.context ?? gestureContext)?.close().catch(() => {});
    settled();
  }
  function failed(reason: unknown) {
    if (lifetime.signal.aborted) return;
    const report = !handedOff && !signal.aborted;
    stop();
    if (report) onFailure(asError(reason));
  }
  function finish() {
    if (!command || lifetime.signal.aborted) throw new Error('Die Sprachaufnahme wurde unterbrochen.');
    try { return wavRecording(command); }
    finally { stop(); }
  }
  function onFrame(handler: (pcm:Int16Array)=>void) {
    commandFrame = handler;
    return () => { if (commandFrame === handler) commandFrame = undefined; };
  }
  async function process() {
    if (processing || !sessionId || !input || lifetime.signal.aborted) return;
    processing = true;
    try {
      // Batch 96–288 ms per native request, never run two detections concurrently.
      while (pending.length >= 3 && !lifetime.signal.aborted && !handedOff) {
        const batch = pending.splice(0, maxBatchFrames);
        const reset = audioGap;
        audioGap = false;
        requestStarted = performance.now();
        const {detected, matchedAt} = await request<{detected:boolean; matchedAt?:number}>('/process', 'POST', {sessionId, pcm:encodePcm(joinFrames(batch)), reset});
        if (lifetime.signal.aborted) return;
        if (audioGap) {
          // The command following this batch may already have been dropped.
          // A native hit consumes its session, even when we discard the hit.
          history.length = 0;
          if (detected) {
            requestStarted = performance.now();
            await startSession();
          }
          continue;
        }
        // Keep full frames after the matching window as command audio even if
        // the native side found the word near the beginning of a large batch.
        const suffix = detected && matchedAt !== undefined ? batch.splice(Math.ceil(matchedAt / frameSamples)) : [];
        history.push(...batch);
        history.splice(0, Math.max(0, history.length - historyFrames));
        if (detected) {
          sessionId = undefined; // Rust releases a matched session.
          signal.removeEventListener('abort', stop);
          const pendingSpeech = suffix.concat(pending.splice(0));
          command = history.splice(0).concat(pendingSpeech);
          handedOff = true;
          try { onDetected({...input, signal:lifetime.signal, pendingSpeech, onFrame, finish, stop}); }
          catch (error) { handedOff = false; throw error; }
          settled();
        }
      }
    } catch (e) { failed(e); }
    finally { processing = false; }
  }
  function receive(pcm: Int16Array) {
    if (command) {
      if (command.length >= 1500) { failed(new Error('Die Sprachaufnahme wurde unterbrochen.')); return; }
      command.push(pcm);
      commandFrame?.(pcm);
    } else {
      if (pending.length >= maxPendingFrames) {
        if (processing && performance.now() - requestStarted > 10000) {
          failed(new Error('Die lokale Rufworterkennung antwortet nicht mehr. Öffne das Dashboard erneut.'));
          return;
        }
        // Keep the most recent second. Never join audio across a dropped interval.
        pending.splice(0, pending.length - 32);
        audioGap = true;
      }
      pending.push(pcm);
      // Quiet audio still reaches the detector, in fewer native/SQLite calls.
      if (pending.length >= maxBatchFrames || (pending.length >= 3 && pcm.some(value => Math.abs(value) > 160))) void process();
    }
  }
  if (signal.aborted) { stop(); return; }
  signal.addEventListener('abort', stop, {once:true});
  try {
    await startSession();
    if (lifetime.signal.aborted) return;
    input = await openInput(lifetime.signal, receive, failed, gestureContext);
    if (lifetime.signal.aborted) { void input.context.close().catch(() => {}); return; }
    await done;
  } catch (e) { failed(e); }
}
