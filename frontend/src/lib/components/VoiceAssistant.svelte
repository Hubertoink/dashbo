<script lang="ts">
  import VoiceResponse from './VoiceResponse.svelte';
  import { onMount } from 'svelte';
  import { get } from 'svelte/store';
  import { beforeNavigate } from '$app/navigation';
  import { desktopRequest } from '$lib/desktop';
  import { createVoiceEvent, readVoiceDay, readNextVoiceEvent, voiceCalendarCatalog } from '$lib/voiceCalendar';
  import { prepareCalendarChange, chooseCalendarChange, applyCalendarChange, type CalendarChangeArgs, type CalendarChangeStep } from '$lib/voiceCalendarChange';
  import { isBinaryClarification, matchSpokenCalendarAnswer } from '$lib/voiceCalendarAnswer';
  import { findMusic, playMusic, listMusicCrates, musoPlayback, type MusicQuery, type MusicSuggestion } from '$lib/stores/muso';
  import { crateSummary, listedCrateQuery, planMusic, exactChoice, type ListedCrates, type OfferedMusic, type PlayedMusic } from '$lib/voiceMusic';
  import { fieldVoiceLevel, updateFieldVoiceLevel } from '$lib/livingField/audio';
  import { readVoiceAutoSend } from '$lib/voicePreferences';
  import { monitorSpeech } from '$lib/voiceActivity';
  import type { ToastVariant } from '$lib/stores/toast';
  import MicrophoneButton, { type VoicePhase } from './MicrophoneButton.svelte';

  type Action =
    | {name:'read_calendar_day'; args:{date:string}}
    | {name:'next_calendar_event'; args:Record<string, never>}
    | {name:'create_calendar_event'; args:Parameters<typeof createVoiceEvent>[0]}
    | {name:'propose_calendar_change'; args:CalendarChangeArgs}
    | {name:'calendar_prompt_reply'; args:{answer:string}}
    | {name:'list_music_crates'; args:Record<string,never>}
    | {name:'dismiss_music_offer'; args:Record<string,never>}
    | {name:'play_music'; args:{mode:'play'|'suggest';other:boolean;artist:string|null;genre:string|null;album:string|null;room:string|null;year:number|null;category:'new'|'crates'|null;crateName:string|null}}
    | {name:'clarify'; args:{question:string}};
  type Reply = {transcript:string; action:Action};
  type Turn = {role:'user'|'assistant';content:string};
  export let active = false;
  export let selectedDay: string;
  export let onActivity: () => void;
  let phase: VoicePhase = 'ready';
  let context: Turn[] = [];
  let offered: OfferedMusic | null = null;
  let playedMusic: PlayedMusic | null = null;
  let awaitingReply = false;
  let binaryClarification = false;
  let calendarPrompt: Exclude<CalendarChangeStep,{kind:'done'}> | null = null;
  let crateList: ListedCrates | null = null;
  let recorder: MediaRecorder | null = null;
  let stream: MediaStream | null = null;
  let audioContext: AudioContext | null = null;
  let inputNode: MediaStreamAudioSourceNode | null = null;
  let output: AudioBufferSourceNode | null = null;
  let analyser: AnalyserNode | null = null;
  let frame = 0;
  let timer: ReturnType<typeof setTimeout>;
  let detector: ReturnType<typeof monitorSpeech> | null = null;
  let pauseProgress = 0;
  let automatic = false;
  const quietLine = 'M0 16H128';
  let waveLine = quietLine;
  let revision = 0;
  let conversationDay = '';
  let speakerQuietAt = 0;
  let toastText = '';
  let toastAudioFailed = false;
  let toastVariant: ToastVariant = 'info';
  let toastTimer: ReturnType<typeof setTimeout>;
  $: active = phase !== 'ready' || awaitingReply;
  $: if (calendarPrompt && conversationDay !== selectedDay) cancel();

  function post<T>(action: string, value: unknown) {
    return desktopRequest<T>('/desktop/voice/' + action, {method:'POST', body:JSON.stringify(value)});
  }
  function dismissToastLater() {
    clearTimeout(toastTimer);
    if (awaitingReply) return;
    toastTimer = setTimeout(() => { toastText = ''; }, toastVariant === 'success' ? 5200 : 6800);
  }
  function notify(text: string, variant: ToastVariant, holdForSpeech = false) {
    clearTimeout(toastTimer);
    const line = text.replace(/\s+/g,' ').trim();
    toastText = !calendarPrompt && line.length > 200 ? line.slice(0, 197).replace(/\s+\S*$/, '') + '…' : line;
    toastVariant = variant;
    toastAudioFailed = false;
    onActivity();
    if (!holdForSpeech) dismissToastLater();
    return toastText;
  }
  function portal(node: HTMLElement) {
    document.body.append(node);
    return { destroy: () => node.remove() };
  }
  function clearToast() {
    clearTimeout(toastTimer);
    toastText = '';
  }
  function stopMeter() {
    cancelAnimationFrame(frame);
    analyser?.disconnect();
    analyser = null;
    fieldVoiceLevel.set(0);
    waveLine = quietLine;
  }
  function drawWave(samples: Float32Array, span: number) {
    // Align on a rising zero crossing so a steady note has a steady trace.
    let start = 1;
    while (start < samples.length - span && !(samples[start - 1] <= 0 && samples[start] > 0)) start++;
    let path = 'M0 16';
    let previousY = 16;
    let peak = 0;
    for (let point = 1; point <= 32; point++) {
      const from = start + Math.floor((point - 1) * span / 32);
      const to = start + Math.floor(point * span / 32);
      let sum = 0;
      for (let i = from; i < to; i++) sum += samples[i];
      const value = sum / (to - from);
      peak = Math.max(peak, Math.abs(value));
      const taper = Math.min(1, point / 3, (32 - point) / 3);
      const y = 16 - 14 * Math.tanh(6 * value) * taper;
      path += ' Q' + (point * 4 - 4) + ' ' + previousY.toFixed(1) + ' ' + (point * 4 - 2) + ' ' + ((previousY + y) / 2).toFixed(1);
      previousY = y;
    }
    return peak < .0025 ? quietLine : path + ' T128 16';
  }
  function measure(source: AudioNode, playback: boolean) {
    stopMeter();
    const meter = source.context.createAnalyser();
    meter.fftSize = 1024;
    source.connect(meter);
    if (playback) meter.connect(source.context.destination);
    analyser = meter;
    const samples = new Float32Array(meter.fftSize);
    const span = Math.min(samples.length / 2, Math.round(source.context.sampleRate * .009));
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
    let last = 0;
    function sample(now: number) {
      if (analyser !== meter) return;
      if (now - last >= (reduced.matches ? 90 : 42)) {
        last = now;
        meter.getFloatTimeDomainData(samples);
        updateFieldVoiceLevel(samples);
        waveLine = drawWave(samples, span);
      }
      frame = requestAnimationFrame(sample);
    }
    frame = requestAnimationFrame(sample);
  }
  function releaseInput() {
    clearTimeout(timer);
    detector?.stop();
    detector = null;
    pauseProgress = 0;
    automatic = false;
    if (recorder) {
      recorder.onstop = recorder.onerror = recorder.ondataavailable = null;
      if (recorder.state === 'recording') recorder.stop();
    }
    recorder = null;
    inputNode?.disconnect();
    inputNode = null;
    stream?.getTracks().forEach(track => track.stop());
    stream = null;
    stopMeter();
  }
  function allowOutputToDrain() {
    if (!audioContext) return;
    // Audio already in the device queue can still reach the microphone after stop().
    const latency = (audioContext.baseLatency || 0) + (audioContext.outputLatency || 0);
    speakerQuietAt = performance.now() + Math.ceil(latency * 1000) + 180;
  }
  function stopOutput() {
    if (!output) return;
    output.onended = null;
    output.stop();
    output.disconnect();
    allowOutputToDrain();
    output = null;
    stopMeter();
  }
  function cancel() {
    revision++;
    releaseInput();
    stopOutput();
    if (audioContext) void audioContext.close().catch(() => {});
    audioContext = null;
    clearToast();
    context = [];
    offered = null;
    playedMusic = null;
    calendarPrompt = null;
    binaryClarification = false;
    awaitingReply = false;
    crateList = null;
    phase = 'ready';
  }
  async function say(text: string, current: number) {
    const device = audioContext;
    if (!device) return;
    const {audio,mime} = await post<{audio:string;mime:string}>('speak', {text});
    if (current !== revision) return;
    if (!['audio/mpeg', 'audio/wav'].includes(mime) || !audio) throw new Error('Ungültige Sprachausgabe.');
    const bytes = Uint8Array.from(atob(audio), char => char.charCodeAt(0));
    const buffer = await device.decodeAudioData(bytes.buffer);
    if (current !== revision) return;
    await device.resume();
    if (current !== revision) return;
    const source = device.createBufferSource();
    source.buffer = buffer;
    output = source;
    measure(source, true);
    source.onended = () => {
      if (current !== revision || output !== source) return;
      source.disconnect(); allowOutputToDrain(); output = null; stopMeter(); phase = 'ready';
      onActivity();
      void device.suspend().catch(() => {});
    };
    source.start();
    dismissToastLater();
  }
  async function respond(message: string, variant: ToastVariant, current: number) {
    if (current !== revision) return;
    const feedback = notify(message, variant, true);
    phase = 'speaking';
    try { await say(feedback, current); }
    catch {
      if (current !== revision) return;
      stopOutput();
      phase = 'ready';
      void audioContext?.suspend().catch(() => {});
      notify(feedback, variant);
      toastAudioFailed = true;
    }
  }
  function shortName(name: string, limit: number) {
    const clean = name.trim();
    return clean.length <= limit ? clean : clean.slice(0,limit-1).replace(/[\uD800-\uDBFF]$/u,'').trimEnd() + '…';
  }
  async function playConfirmed(query: MusicQuery, scope: MusicQuery, pair: OfferedMusic|null, user: string, current: number) {
    const record = await playMusic(query);
    if (current !== revision) return;
    const message = 'Jetzt läuft ' + shortName(record.album,78) + ' von ' + shortName(record.artist,78) + '.';
    playedMusic = {query:scope,record,pair,statusAtPlay:get(musoPlayback)};
    context = [{role:'user',content:user}, {role:'assistant',content:message}];
    await respond(message,'success',current);
  }
  async function pickOffer(item: MusicSuggestion) {
    const pair = offered;
    if (!pair || !pair.items.includes(item) || !['ready','speaking'].includes(phase)) return;
    const current = ++revision;
    stopOutput();
    clearToast();
    awaitingReply = false;
    offered = null;
    phase = 'acting';
    void audioContext?.resume().catch(() => {});
    try { await playConfirmed(exactChoice(item,pair),pair.query,pair,'Spiele das ausgewählte Album.',current); }
    catch(e) { if (current === revision) await respond(e instanceof Error ? e.message : String(e),'error',current); }
  }
  async function showCalendarStep(step: CalendarChangeStep, current: number) {
    if (current !== revision) return;
    calendarPrompt = step.kind === 'done' ? null : step;
    awaitingReply = calendarPrompt !== null;
    await respond(step.message, 'info', current);
  }
  async function answerCalendarPrompt(choice: string, spokenRevision?: number) {
    const pending = calendarPrompt;
    if (!pending || (spokenRevision === undefined && phase !== 'ready' && phase !== 'speaking')) return;
    if (spokenRevision !== undefined && spokenRevision !== revision) return;
    const current = ++revision;
    stopOutput();
    calendarPrompt = null;
    awaitingReply = false;
    phase = 'acting';
    try {
      if (choice === 'no') {
        await respond('In Ordnung, der Kalender bleibt wie er ist.', 'info', current);
      } else if (pending.kind === 'confirm' && choice === 'yes') {
        const message = await applyCalendarChange(pending);
        await respond(message, 'success', current);
      } else if (pending.kind === 'choose' && pending.choices.some(item => item.id === choice)) {
        await showCalendarStep(await chooseCalendarChange(pending, choice), current);
      } else {
        await showCalendarStep(pending, current);
      }
    } catch (e) {
      if (current === revision) await respond(e instanceof Error ? e.message : String(e), 'error', current);
    }
  }
  function answerClarification(answer: 'Ja' | 'Nein') {
    if (!binaryClarification || !awaitingReply || (phase !== 'ready' && phase !== 'speaking')) return;
    const current = ++revision;
    stopOutput();
    void run(answer, current);
  }
  async function run(input: Blob | 'Ja' | 'Nein', current: number) {
    releaseInput();
    phase = 'processing';
    try {
      if (typeof input !== 'string' && !input.size) throw new Error('Die Aufnahme enthält keinen Ton.');
      const request = typeof input === 'string' ? {typedAnswer:input} : {audio:await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result).split(',')[1]);
        reader.onerror = () => reject(new Error('Die Aufnahme konnte nicht gelesen werden.'));
        reader.readAsDataURL(input);
      }), format:input.type.includes('mp4') ? 'mp4' : input.type.includes('ogg') ? 'ogg' : 'webm'};
      if (current !== revision) return;
      const pending = calendarPrompt;
      const catalog = pending ? null : await voiceCalendarCatalog();
      if (current !== revision) return;
      const musicContext = {offers:Boolean(offered || playedMusic?.pair),offerCount:offered?.items.length ?? 0,played:Boolean(playedMusic)};
      const reply = await post<Reply>('command', {...request,context,catalog,selectedDate:conversationDay,musicContext,calendarReply:pending?.kind});
      if (current !== revision) return;
      phase = 'acting';
      const {action} = reply;
      if (pending) {
        if (pending !== calendarPrompt) return;
        const choice = action.name === 'calendar_prompt_reply' ? matchSpokenCalendarAnswer(action.args.answer, pending) : null;
        if (choice !== null) await answerCalendarPrompt(choice, current);
        else await showCalendarStep(pending, current);
        return;
      }
      awaitingReply = false;
      binaryClarification = false;
      if (action.name === 'clarify') {
        offered = null;
        awaitingReply = true;
        binaryClarification = isBinaryClarification(action.args.question);
        context = [...context, {role:'user' as const,content:reply.transcript}, {role:'assistant' as const,content:action.args.question}].slice(-6);
        await respond(action.args.question, 'info', current);
      } else {
        context = [];
        const previousOffers = offered;
        offered = null;
        const previousList = crateList;
        crateList = null;
        if (action.name !== 'play_music') playedMusic = null;
        let message: string;
        if (action.name === 'dismiss_music_offer') message = 'In Ordnung.';
        else if (action.name === 'read_calendar_day') message = await readVoiceDay(action.args.date);
        else if (action.name === 'next_calendar_event') message = await readNextVoiceEvent();
        else if (action.name === 'create_calendar_event') message = await createVoiceEvent(action.args, catalog?.calendarId);
        else if (action.name === 'propose_calendar_change') {
          await showCalendarStep(await prepareCalendarChange(action.args), current);
          return;
        }
        else if (action.name === 'list_music_crates') {
          const continuing = previousList && /\b(?:noch|weitere\w*|weiter)\b/iu.test(reply.transcript);
          const names = continuing ? previousList.names : await listMusicCrates();
          if (current !== revision) return;
          const start = continuing ? previousList.next : 0;
          const page = crateSummary(names, start);
          message = page.message;
          if (start < page.next) {
            crateList = {names,start,next:page.next};
            // The local page resolves a selected position. Keep the actual names off the model input.
            context = [{role:'assistant',content:'Ich habe Crate-Namen vorgelesen. Eine Auswahl nach Position verwendet play_music, category=crates, crateName=null. Für weitere Namen list_music_crates verwenden.'}];
          }
        } else if (action.name === 'play_music') {
          const {mode, ...filters} = action.args;
          const criteria = listedCrateQuery(filters,previousList,reply.transcript);
          const plan = mode === 'suggest' && !criteria.other ? {query:criteria,scope:criteria,pair:null}
            : planMusic(criteria,previousOffers,playedMusic,reply.transcript,mode,
              previousOffers || playedMusic?.pair ? get(musoPlayback) : null);
          if ('choose' in plan) {
            offered = plan.choose;
            awaitingReply = true;
            message = 'Welches Album meinst du? Tippe darauf oder sag „das erste“ oder „das zweite“.';
            context = [{role:'user',content:reply.transcript},{role:'assistant',content:message}];
            await respond(message,'info',current);
            return;
          }
          if (mode === 'suggest') {
            const albums = (await findMusic(plan.query)).slice(0, 2);
            if (current !== revision) return;
            if (!albums.length) {
              message = criteria.other ? 'Ich habe kein weiteres passendes Album gefunden.' :
                criteria.category === 'new' ? 'Unter NEU habe ich kein passendes Album gefunden.' :
                criteria.crateName ? 'In der Crate ' + criteria.crateName + ' habe ich kein passendes Album gefunden.' :
                criteria.category === 'crates' ? 'In deinen Crates habe ich kein passendes Album gefunden.' : 'Kein passendes Album in Muso gefunden.';
            } else {
              message = albums.map(item => shortName(item.album,36) + ' von ' + shortName(item.artist,34)).join(' oder ') +
                (albums.length === 2 ? '. Welches möchtest du hören?' : '. Möchtest du es hören?');
              offered = {items:albums,query:plan.scope};
              awaitingReply = true;
              context = [{role:'user', content:reply.transcript}, {role:'assistant', content:message}];
            }
          } else if (mode === 'play') {
            await playConfirmed(plan.query,plan.scope,plan.pair,reply.transcript,current);
            return;
          } else throw new Error('Unbekannter Musikauftrag.');
        } else throw new Error('Unbekannter Sprachauftrag.');
        await respond(message, 'success', current);
      }
    } catch (e) {
      if (current === revision) await respond(e instanceof Error ? e.message : String(e), 'error', current);
    }
  }
  async function start() {
    const current = ++revision;
    automatic = readVoiceAutoSend();
    stopOutput();
    if (!awaitingReply && !crateList) conversationDay = selectedDay;
    clearToast();
    phase = 'starting';
    try {
      // Resume during the gesture so that later asynchronous speech can play in WebView2.
      const device = audioContext ??= new AudioContext();
      await device.resume();
      if (current !== revision) return;
      const config = await desktopRequest<{configured:boolean}>('/desktop/voice/config');
      if (current !== revision) return;
      if (!config.configured) {
        phase = 'ready';
        void device.suspend().catch(() => {});
        notify('Hinterlege unter Einstellungen → Sprachsteuerung deinen OpenAI-API-Schlüssel.', 'info');
        return;
      }
      if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder !== 'function') throw new Error('Diese App kann nicht auf das Mikrofon zugreifen.');
      const drain = speakerQuietAt - performance.now();
      if (drain > 0) {
        await new Promise<void>(resolve => setTimeout(resolve, drain));
        if (current !== revision) return;
      }
      const audio = await navigator.mediaDevices.getUserMedia({audio:{echoCancellation:true,noiseSuppression:true}});
      if (current !== revision) { audio.getTracks().forEach(t => t.stop()); return; }
      stream = audio;
      const mimeType = ['audio/webm;codecs=opus','audio/mp4','audio/ogg;codecs=opus'].find(t => MediaRecorder.isTypeSupported(t));
      if (!mimeType) throw new Error('Keine unterstützte Mikrofonaufnahme verfügbar.');
      const rec = new MediaRecorder(audio, {mimeType,audioBitsPerSecond:48000});
      const chunks: Blob[] = [];
      rec.ondataavailable = e => { if (e.data.size) chunks.push(e.data); };
      rec.onstop = () => {
        if (current !== revision) return;
        if (phase === 'processing') void run(new Blob(chunks,{type:rec.mimeType}),current);
        else discardRecording('Die Aufnahme wurde unterbrochen.');
      };
      rec.onerror = () => { if (current === revision) { cancel(); notify('Die Aufnahme wurde unterbrochen.', 'error'); } };
      recorder = rec;
      inputNode = device.createMediaStreamSource(audio);
      measure(inputNode, false);
      rec.start();
      timer = setTimeout(() => {
        if (!automatic || detector?.heard) finishRecording();
        else discardRecording('Das Aufnahmelimit von 45 Sekunden ist erreicht.');
      },45000);
      if (automatic) {
        detector = monitorSpeech(device, inputNode, {
          progress: fraction => { pauseProgress = fraction; },
          end: result => {
            if (current !== revision || rec.state !== 'recording') return;
            if (result === 'send') finishRecording();
            else discardRecording('Ich habe keine Sprache gehört.');
          },
          unavailable: () => {
            if (current !== revision || rec.state !== 'recording') return;
            automatic = false; pauseProgress = 0; phase = 'listening';
            notify('Pausenerkennung nicht verfügbar. Tippe zum Senden erneut.', 'info');
          }
        });
        await detector.ready;
      }
      if (current === revision && rec.state === 'recording') phase = 'listening';
    } catch (e) {
      if (current !== revision) return;
      releaseInput(); phase = 'ready';
      void audioContext?.suspend().catch(() => {});
      const message = e instanceof DOMException && e.name === 'NotAllowedError' ? 'Der Mikrofonzugriff wurde nicht erlaubt.' : e instanceof Error ? e.message : String(e);
      notify(message, 'error');
    }
  }
  function finishRecording() {
    if (recorder?.state === 'recording') {
      clearTimeout(timer);
      detector?.stop();
      phase = 'processing';
      recorder.stop();
    }
  }
  function discardRecording(message: string) {
    revision++;
    releaseInput();
    phase = 'ready';
    void audioContext?.suspend().catch(() => {});
    notify(message, 'info');
  }
  function toggle() {
    onActivity();
    if (phase === 'listening') finishRecording();
    else if (phase === 'starting' || phase === 'processing') cancel();
    else if (phase !== 'acting') void start();
  }
  beforeNavigate(cancel);
  onMount(() => {
    const hidden = () => { if (document.hidden) cancel(); };
    const profileChanged = (event: StorageEvent) => {
      if (event.key === 'dashbo_token' || event.key === null) cancel();
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && (phase !== 'ready' || awaitingReply) && phase !== 'acting' && !document.querySelector('dialog:modal')) {
        event.preventDefault(); cancel();
      }
    };
    document.addEventListener('visibilitychange', hidden);
    document.addEventListener('keydown', escape);
    window.addEventListener('storage', profileChanged);
    return () => {
      document.removeEventListener('visibilitychange',hidden);
      document.removeEventListener('keydown',escape);
      window.removeEventListener('storage',profileChanged);
      cancel();
    };
  });
</script>

<MicrophoneButton {toggle} {phase} {waveLine} {automatic} {pauseProgress} followup={awaitingReply || Boolean(crateList)}
  responding={Boolean((calendarPrompt || awaitingReply) && (toastText || calendarPrompt?.message) && (phase === 'speaking' || phase === 'ready'))}>
  <VoiceResponse prompt={calendarPrompt} text={toastText} variant={toastVariant} audioFailed={toastAudioFailed}
    binary={binaryClarification} albums={offered?.items ?? []} speaking={phase === 'speaking'} {waveLine}
    chooseAlbum={pickOffer} chooseCalendar={answerCalendarPrompt} answer={answerClarification} record={toggle} close={cancel} />
</MicrophoneButton>
<div use:portal class="voice-status">
  {#if toastText && !awaitingReply && !calendarPrompt}
    <p role="status" aria-live="polite" aria-atomic="true" data-voice-toast={toastVariant}>{toastText}{#if toastAudioFailed}<small>Sprachausgabe nicht verfügbar.</small>{/if}</p>
  {/if}
</div>

<style>
  .voice-status { position: fixed; left: 50%; bottom: max(24px,env(safe-area-inset-bottom)); transform: translateX(-50%); width: max-content; max-width: min(440px, 72vw); z-index: 210; pointer-events: none; }
  .voice-status p { margin: 0; padding: 10px 16px; border: 1px solid #ffffff36; border-radius: 12px; background: url('../assets/dialog-grain.png') 0 0 / 80px 80px, rgb(37 37 37 / 78%); color: #f5f5f5; box-shadow: 0 5px 20px #0005; backdrop-filter: blur(18px) saturate(45%); font-size: 14px; line-height: 1.35; overflow-wrap: anywhere; }
  .voice-status p[data-voice-toast=error] { border-color: #efb4b17a; }
  .voice-status small { display: block; margin-top: 3px; color: #dec9c9; }
  @media (max-width: 720px) { .voice-status { left: max(12px,env(safe-area-inset-left)); transform: none; max-width: calc(100vw - 172px); } }
</style>
