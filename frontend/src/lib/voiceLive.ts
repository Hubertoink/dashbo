import { readLiveVoice } from './voicePreferences';
import { voiceRequest } from './api';

type LiveHandlers = {
  ready: () => void;
  command: (text: string) => Promise<string>;
  stop: (reason: string) => void;
};

// Keep each delegation tied to its own transcript. Never replay a completed command.
export function liveTasks(command: LiveHandlers['command'], send: (event: object) => void) {
  const seen = new Set<string>();
  const fragments: {text: string; start: number}[] = [];
  let queue = Promise.resolve();
  return (event: {type: string; delta?: string; start_ms?: number; offset_ms?: number;
    delegation?: {id: string; target: string}}) => {
    if (event.type === 'session.input_transcript.delta' && event.delta) {
      fragments.push({text: event.delta, start: event.start_ms ?? 0});
    }
    const task = event.delegation;
    if (event.type !== 'session.delegation.created' || task?.target !== 'client' || !task.id || seen.has(task.id)) return;
    seen.add(task.id);
    const cutoff = event.offset_ms ?? Infinity;
    let text = '';
    while (fragments.length && fragments[0].start <= cutoff) text += fragments.shift()!.text;
    queue = queue.then(async () => {
      const content = text.trim() ? await command(text.trim()) : 'Bitte wiederhole den Auftrag.';
      send({type:'session.commentary.append', delegation_id:task.id, content:content.slice(0,600)});
    }).catch(() => send({type:'session.commentary.append', delegation_id:task.id,
      content:'Der Auftrag konnte nicht bestätigt werden. Bitte prüfe das Ergebnis in Dashbo.'}));
    return queue;
  };
}

export async function connectLive(stream: MediaStream, device: AudioContext, signal: AbortSignal, handlers: LiveHandlers) {
  const pc = new RTCPeerConnection();
  const events = pc.createDataChannel('oai-events');
  const audio = new Audio();
  let source: MediaStreamAudioSourceNode | undefined;
  let timer: ReturnType<typeof setTimeout>;
  const stop = (reason: string) => { if (!signal.aborted) handlers.stop(reason); };
  signal.addEventListener('abort', () => {
    clearTimeout(timer);
    source?.disconnect();
    audio.srcObject = null;
    events.close();
    pc.close();
  }, {once:true});
  const idle = () => {
    clearTimeout(timer);
    timer = setTimeout(() => stop('Live-Gespräch nach 60 Sekunden Pause beendet.'), 60000);
  };
  timer = setTimeout(() => stop('GPT-Live hat nicht rechtzeitig geantwortet.'), 25000);
  const tasks = liveTasks(handlers.command, event => {
    if (events.readyState === 'open') events.send(JSON.stringify(event));
  });
  events.onmessage = ({data}) => {
    if (signal.aborted) return;
    try {
      const event = JSON.parse(data);
      if (event.type === 'session.started') { idle(); handlers.ready(); }
      if (event.type === 'session.input_transcript.delta' || event.type === 'session.output_transcript.delta') idle();
      if (event.type === 'error' || event.type === 'session.error' || event.type === 'session.ended') {
        stop('GPT-Live hat die Verbindung beendet.');
        return;
      }
      void tasks(event);
    } catch { stop('Ungültige Antwort von GPT-Live.'); }
  };
  events.onclose = events.onerror = () => stop('Live-Verbindung unterbrochen.');
  pc.onconnectionstatechange = () => {
    if (pc.connectionState === 'failed') stop('Live-Verbindung fehlgeschlagen.');
  };
  pc.ontrack = ({track}) => {
    if (signal.aborted || track.kind !== 'audio') return;
    const remote = new MediaStream([track]);
    // Keep an audio element attached for WebView2, play via the unlocked context.
    audio.muted = true;
    audio.srcObject = remote;
    void audio.play().catch(() => {});
    source = device.createMediaStreamSource(remote);
    source.connect(device.destination);
  };
  for (const track of stream.getAudioTracks()) {
    track.onended = () => stop('Mikrofon getrennt.');
    pc.addTrack(track, stream);
  }
  await pc.setLocalDescription(await pc.createOffer());
  if (pc.iceGatheringState !== 'complete') await new Promise<void>(resolve => {
    const done = () => { clearTimeout(limit); resolve(); };
    const limit = setTimeout(done, 3500);
    signal.addEventListener('abort', done, {once:true});
    pc.onicegatheringstatechange = () => { if (pc.iceGatheringState === 'complete') done(); };
  });
  if (signal.aborted) return;
  const {sdp} = await voiceRequest<{sdp:string}>('live', {
    method:'POST', body:JSON.stringify({sdp:pc.localDescription?.sdp, voice:readLiveVoice()})
  });
  if (!signal.aborted) await pc.setRemoteDescription({type:'answer', sdp});
}
