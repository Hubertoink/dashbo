<script lang="ts">
  import VoiceResponse from './VoiceResponse.svelte';
  import { onMount } from 'svelte';
  import { get } from 'svelte/store';
  import { afterNavigate, beforeNavigate } from '$app/navigation';
  import { desktopRequest, isDesktop } from '$lib/desktop';
  import { voiceRequest, createVoiceTextNote, createTodo, getStoredToken } from '$lib/api';
  import { connectLive } from '$lib/voiceLive';
  import { createVoiceEvents, createVoiceEvent, readVoiceDay, readNextVoiceEvent, voiceCalendarCatalog } from '$lib/voiceCalendar';
  import { prepareCalendarChange, chooseCalendarChange, applyCalendarChange, type CalendarChangeArgs, type CalendarChangeStep } from '$lib/voiceCalendarChange';
  import { isBinaryClarification, matchSpokenCalendarAnswer } from '$lib/voiceCalendarAnswer';
  import { beginHue, replyHue, hueLabel, hueMemoryFresh, type HueCommand, type HuePrompt, type HueStep, type HueMemory } from '$lib/voiceHue';
  import { findMusic, playMusic, listMusicCrates, musoPlayback, type MusicQuery, type MusicSuggestion } from '$lib/stores/muso';
  import { crateSummary, listedCrateQuery, planMusic, exactChoice, type ListedCrates, type OfferedMusic, type PlayedMusic } from '$lib/voiceMusic';
  import { fieldVoiceLevel, updateFieldVoiceLevel } from '$lib/livingField/audio';
  import { readVoiceLive, readVoiceAutoSend, readWakeWordEnabled, wakeWordPreferenceEvent } from '$lib/voicePreferences';
  import { openVoiceMicrophone } from '$lib/voiceMicrophone';
  import { getWakeWordStatus, listenForWakeWord, recordPcmCommand, type VoicePcmCapture } from '$lib/wakeWord';
  import { monitorSpeech } from '$lib/voiceActivity';
  import type { ToastVariant } from '$lib/stores/toast';
  import MicrophoneButton, { type VoicePhase } from './MicrophoneButton.svelte';

  type Action =
    | {name:'read_calendar_day'; args:{date:string}}
    | {name:'next_calendar_event'; args:Record<string, never>}
    | {name:'create_calendar_events'; args:{events:Parameters<typeof createVoiceEvents>[0]}}
    | {name:'create_calendar_event'; args:Parameters<typeof createVoiceEvent>[0]}
    | {name:'create_todo'; args:{title:string}}
    | {name:'create_note'; args:{text:string}}
    | {name:'propose_calendar_change'; args:CalendarChangeArgs}
    | {name:'calendar_prompt_reply'; args:{answer:string}}
    | {name:'control_hue'; args:HueCommand}
    | {name:'hue_prompt_reply'; args:{answer:string}}
    | {name:'list_music_crates'; args:Record<string,never>}
    | {name:'dismiss_music_offer'; args:Record<string,never>}
    | {name:'cancel_dictation'; args:Record<string,never>}
    | {name:'play_music'; args:{mode:'play'|'suggest';other:boolean;artist:string|null;genre:string|null;album:string|null;room:string|null;year:number|null;category:'new'|'crates'|null;crateName:string|null}}
    | {name:'no_command'; args:Record<string,never>}
    | {name:'clarify'; args:{question:string}};
  type Reply = {transcript:string; action:Action};
  type Turn = {role:'user'|'assistant';content:string};
  export let active = false;
  export let selectedDay: string;
  export let profileId: string;
  let phase: VoicePhase = 'ready';
  let context: Turn[] = [];
  let offered: OfferedMusic | null = null;
  let playedMusic: PlayedMusic | null = null;
  let awaitingReply = false;
  let binaryClarification = false;
  let calendarPrompt: Exclude<CalendarChangeStep,{kind:'done'}> | null = null;
  let huePrompt:HuePrompt|null = null;
  let recentHue:HueMemory|null = null;
  $: hueDialog = huePrompt ? {kind:'choose' as const,message:toastText,choices:huePrompt.choices.map((t,index)=>({id:String(index+1),label:hueLabel(t)}))} : null;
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
  let conversationProfile = '';
  let takingReply = false;
  let openedAutomatically = false;
  let replyHint = '';
  const openedQuestions = new Set<string>();
  const maxAutomaticReplies = 3;
  let pcmSetup: AbortController | null = null;
  let pcmCapture: VoicePcmCapture | null = null;
  let wakeListener: AbortController | null = null;
  let wakeEnabled = false;
  let dashboardVisible = false;
  let navigating = false;
  let session: string | null = null;
  let live: AbortController | null = null;
  let liveFeedback = '';
  let wakeTurn = false;
  let toastText = '';
  let toastAudioFailed = false;
  let toastVariant: ToastVariant = 'info';
  let toastTimer: ReturnType<typeof setTimeout>;
  $: active = phase !== 'ready' || awaitingReply;
  $: if (calendarPrompt && conversationDay !== selectedDay) cancel();
  $: if (conversationProfile && conversationProfile !== profileId) cancel();
  $: armWakeWord(phase === 'ready' && wakeEnabled && dashboardVisible, profileId);

  function stopWakeListener() {
    wakeListener?.abort();
    wakeListener = null;
  }
  function wakeSessionValid() {
    return dashboardVisible && !document.hidden && !!session &&
      getStoredToken() === session && readWakeWordEnabled(profileId);
  }
  function armWakeWord(arm: boolean, profile: string) {
    stopWakeListener();
    if (!arm) return;
    const listener = new AbortController();
    wakeListener = listener;
    const valid = () => !listener.signal.aborted && profile === profileId && phase === 'ready' && wakeSessionValid();
    let retried = false;
    const failed = (err: Error) => {
      if (!valid()) return;
      notify(err.message || 'Die Aktivierungswort-Erkennung wurde unterbrochen.', 'error');
      if (retried || !err.message.startsWith('Die Audioeingabe konnte nicht starten.')) return;
      const retry = (event: Event) => {
        if (!event.isTrusted || !valid()) return;
        if (event instanceof PointerEvent && event.type === 'pointerdown' && event.pointerType !== 'mouse') return;
        retried = true;
        for (const name of gestures) window.removeEventListener(name, retry, true);
        // Unlock this very context while the activating gesture is still on the stack.
        try {
          const device = new AudioContext();
          void device.resume().catch(() => {});
          clearToast();
          void listenForWakeWord(listener.signal, detected, failed, device).catch(failed);
        } catch { notify('Die Audioeingabe konnte nicht gestartet werden.', 'error'); }
      };
      const gestures = ['pointerdown', 'pointerup', 'keydown'];
      for (const name of gestures) window.addEventListener(name, retry, {capture:true, signal:listener.signal});
    };
    const detected = (capture: VoicePcmCapture) => {
      if (!valid() || capture.signal.aborted) {
        capture.stop();
        void capture.context.close().catch(() => {});
        return;
      }
      startFromWake(capture);
    };
    async function listen() {
      if (!valid()) return;
      const [model, config] = await Promise.all([getWakeWordStatus(), voiceRequest<{configured:boolean}>('config')]);
      if (!valid() || !model.trained || !config.configured) return;
      // Wait until the physical speaker queue has drained before reopening input.
      const drain = speakerQuietAt - performance.now();
      if (drain > 0) await new Promise<void>(resolve => setTimeout(resolve, drain));
      if (!valid()) return;
      await listenForWakeWord(listener.signal, detected, failed);
    }
    void listen().catch(failed);
  }

  function post<T>(action: 'command' | 'speak', value: unknown) {
    return voiceRequest<T>(action, {method:'POST', body:JSON.stringify(value)});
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
    takingReply = false;
    openedAutomatically = false;
    if (recorder) {
      recorder.onstop = recorder.onerror = recorder.ondataavailable = null;
      if (recorder.state === 'recording') recorder.stop();
    }
    recorder = null;
    if (pcmCapture) {
      pcmCapture.signal.removeEventListener('abort', pcmInputLost);
      pcmCapture.stop();
      pcmCapture = null;
    }
    pcmSetup?.abort();
    pcmSetup = null;
    inputNode?.disconnect();
    inputNode = null;
    stream?.getTracks().forEach(track => { track.onended = null; track.stop(); });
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
    live?.abort();
    live = null;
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
    huePrompt = null;
    recentHue = null;
    binaryClarification = false;
    awaitingReply = false;
    crateList = null;
    phase = 'ready';
    wakeTurn = false;
    conversationProfile = '';
    openedQuestions.clear();
    replyHint = '';
  }
  function sameConversation() {
    return dashboardVisible && !document.hidden && !navigating && !!session && getStoredToken() === session &&
      profileId === conversationProfile && (!wakeTurn || wakeSessionValid());
  }
  function endWithoutCommand(message = 'Kein Sprachauftrag erkannt.') {
    if (live) { liveFeedback = message; return; }
    cancel();
    notify(message, 'info');
  }
  async function say(text: string, current: number, question: boolean) {
    const device = audioContext;
    if (!device) throw new Error('Sprachausgabe nicht verfügbar.');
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
      source.disconnect(); allowOutputToDrain(); output = null; stopMeter();
      if (question && awaitingReply && sameConversation() && openedQuestions.size < maxAutomaticReplies && !openedQuestions.has(text)) {
        openedQuestions.add(text);
        void start(true);
      } else {
        phase = 'ready';
        void device.suspend().catch(() => {});
      }
    };
    source.start();
    dismissToastLater();
  }
  async function respond(message: string, variant: ToastVariant, current: number) {
    if (current !== revision) return;
    if (live) {
      liveFeedback = message;
      notify(message, variant);
      return;
    }
    if (awaitingReply && openedQuestions.has(message)) {
      endWithoutCommand();
      return;
    }
    const feedback = notify(message, variant, true);
    phase = 'speaking';
    replyHint = '';
    try { await say(feedback, current, variant !== 'error' && awaitingReply); }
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
  function canChooseReply() {
    return phase === 'ready' || phase === 'speaking' || (takingReply && (phase === 'starting' || phase === 'listening'));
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
    if (!pair || !pair.items.includes(item) || !canChooseReply()) return;
    const current = ++revision;
    releaseInput();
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
    if (!pending || (spokenRevision === undefined && !canChooseReply())) return;
    if (spokenRevision !== undefined && spokenRevision !== revision) return;
    const current = ++revision;
    if (!live) releaseInput();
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
    if (!binaryClarification || !awaitingReply || !canChooseReply()) return;
    const current = ++revision;
    stopOutput();
    void run(answer, current);
  }
  async function showHue(step:HueStep,current:number) {
    if (step.changed) window.dispatchEvent(new Event('dashbo:hue-changed'));
    if (current !== revision || !sameConversation()) return;
    recentHue=step.changed && step.target ? {target:step.target,at:Date.now()} : null;
    huePrompt=step.prompt;
    awaitingReply=!!huePrompt;
    await respond(step.message,step.changed?'success':'info',current);
  }
  async function pickHue(id:string) {
    const pending=huePrompt;
    if (!pending || !canChooseReply()) return;
    const current=++revision;
    releaseInput();
    stopOutput();
    phase='acting';
    huePrompt=null;
    awaitingReply=false;
    try { await showHue(await replyHue(pending,id,desktopRequest,()=>current===revision && sameConversation()),current); }
    catch(e) { if (current===revision) await respond(e instanceof Error ? e.message : String(e),'error',current); }
  }
  async function run(input: Blob | 'Ja' | 'Nein' | {liveTranscript:string}, current: number) {
    if (!live) releaseInput();
    phase = 'processing';
    const currentTurn = () => current === revision && sameConversation();
    try {
      if (input instanceof Blob && !input.size) { endWithoutCommand(); return; }
      const request = typeof input === 'string' ? {typedAnswer:input} : 'liveTranscript' in input ? input : {audio:await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result).split(',')[1]);
        reader.onerror = () => reject(new Error('Die Aufnahme konnte nicht gelesen werden.'));
        reader.readAsDataURL(input);
      }), format:input.type === 'audio/wav' ? 'wav' : input.type.includes('mp4') ? 'mp4' : input.type.includes('ogg') ? 'ogg' : 'webm'};
      if (!currentTurn()) return;
      const pending = calendarPrompt;
      const pendingHue = huePrompt;
      const catalog = pending || pendingHue ? null : await voiceCalendarCatalog();
      if (!currentTurn()) return;
      const musicContext = {offers:Boolean(offered || playedMusic?.pair),offerCount:offered?.items.length ?? 0,played:Boolean(playedMusic)};
      const reply = await post<Reply>('command', {...request,context,catalog,timeZone:Intl.DateTimeFormat().resolvedOptions().timeZone,selectedDate:conversationDay,musicContext,calendarReply:pending?.kind,hueReply:!!pendingHue,hueContext:hueMemoryFresh(recentHue)});
      if (!currentTurn()) return;
      phase = 'acting';
      const {action} = reply;
      if (!isDesktop() && ['control_hue','play_music','list_music_crates'].includes(action.name)) {
        await respond('Für Sprachbefehle an Muso und Philips Hue öffne Dashbo auf dem Desktop.', 'info', current);
        return;
      }
      if (action.name === 'no_command') { endWithoutCommand(); return; }
      if (action.name!=='control_hue' && action.name!=='hue_prompt_reply') recentHue=null;
      if (pendingHue) {
        if (pendingHue !== huePrompt || action.name !== 'hue_prompt_reply') return;
        huePrompt=null;
        awaitingReply=false;
        await showHue(await replyHue(pendingHue,action.args.answer,desktopRequest,currentTurn),current);
        return;
      }
      if (pending) {
        if (pending !== calendarPrompt) return;
        const choice = action.name === 'calendar_prompt_reply' ? matchSpokenCalendarAnswer(action.args.answer, pending) : null;
        if (choice !== null) await answerCalendarPrompt(choice, current);
        else endWithoutCommand();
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
        if (action.name === 'dismiss_music_offer' || action.name === 'cancel_dictation') message = 'In Ordnung.';
        else if (action.name === 'control_hue') {
          const previous=recentHue;
          recentHue=null;
          await showHue(await beginHue(action.args,reply.transcript,desktopRequest,currentTurn,previous),current);
          return;
        }
        else if (action.name === 'read_calendar_day') message = await readVoiceDay(action.args.date);
        else if (action.name === 'next_calendar_event') message = await readNextVoiceEvent();
        else if (action.name === 'create_calendar_events') message = await createVoiceEvents(action.args.events, catalog?.calendarId, currentTurn);
        else if (action.name === 'create_calendar_event') message = await createVoiceEvent(action.args, catalog?.calendarId);
        else if (action.name === 'create_todo') {
          const title = action.args.title.trim();
          const result = await createTodo({title});
          if (!result?.ok) throw new Error('Das Speichern der Aufgabe wurde nicht bestätigt.');
          window.dispatchEvent(new Event('todos-changed'));
          if (result.notice) {
            await respond(result.notice, 'info', current);
            return;
          }
          message = 'Aufgabe „' + title + '“ angelegt.';
        }
        else if (action.name === 'create_note') {
          const text = action.args.text.trim();
          const {scribble} = await createVoiceTextNote(text);
          if (!scribble?.id || scribble.text !== text) throw new Error('Das Speichern der Notiz wurde nicht bestätigt.');
          window.dispatchEvent(new Event('scribbles-changed'));
          message = 'Notiz gespeichert.';
        }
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
  function monitorInput(device: AudioContext, source: MediaStreamAudioSourceNode, current: number) {
    const recording = () => current === revision && (pcmCapture !== null || recorder?.state === 'recording');
    timer = setTimeout(() => {
      if (!recording()) return;
      if (openedAutomatically && (!automatic || !detector?.heard)) endWithoutCommand('Antwortzeit abgelaufen.');
      else if (!automatic || detector?.heard) finishRecording();
      else endWithoutCommand('Das Aufnahmelimit von 45 Sekunden ist erreicht.');
    },45000);
    if (!automatic && !openedAutomatically) return;
    detector = monitorSpeech(device, source, {
      progress: fraction => { pauseProgress = fraction; },
      end: result => {
        if (!recording()) return;
        if (result === 'discard') endWithoutCommand('Keine Sprache erkannt.');
        else if (automatic) finishRecording();
      },
      unavailable: () => {
        if (!recording()) return;
        if (openedAutomatically) {
          discardRecording('Sprachpausenerkennung nicht verfügbar. Tippe auf „Antwort sprechen“.');
          return;
        }
        automatic = false; pauseProgress = 0; phase = 'listening';
        notify('Pausenerkennung nicht verfügbar. Tippe zum Senden erneut.', 'info');
      }
    }, pcmCapture ?? undefined);
    return detector.ready;
  }
  function pcmInputLost() {
    if (pcmCapture) discardRecording('Die Mikrofonaufnahme wurde unterbrochen.');
  }
  function startFromWake(capture: VoicePcmCapture) {
    const current = ++revision;
    conversationProfile = profileId;
    openedQuestions.clear();
    replyHint = '';
    pcmCapture = capture;
    wakeTurn = true;
    capture.signal.addEventListener('abort', pcmInputLost, {once:true});
    if (audioContext && audioContext !== capture.context) void audioContext.close().catch(() => {});
    audioContext = capture.context;
    takingReply = awaitingReply;
    if (!takingReply) clearToast();
    if (!awaitingReply && !crateList) conversationDay = selectedDay;
    automatic = readVoiceAutoSend();
    phase = 'listening';
    try {
      // This is the already-running stream, including the worklet's pre-roll.
      // The endpoint attaches immediately, before any async UI/config work.
      void monitorInput(capture.context, capture.source, current);
      measure(capture.source, false);
    } catch { discardRecording('Die Mikrofonaufnahme konnte nicht gestartet werden.'); }
  }
  function startEncodedRecording(audio: MediaStream, current: number): MediaRecorder | null {
    if (typeof MediaRecorder !== 'function') return null;
    for (const mimeType of ['audio/webm;codecs=opus','audio/mp4','audio/ogg;codecs=opus']) {
      let rec: MediaRecorder | undefined;
      try {
        if (!MediaRecorder.isTypeSupported(mimeType)) continue;
        rec = new MediaRecorder(audio, {mimeType,audioBitsPerSecond:48000});
        const chunks: Blob[] = [];
        const format = rec.mimeType || mimeType;
        rec.ondataavailable = e => { if (e.data.size) chunks.push(e.data); };
        rec.onstop = () => {
          if (current !== revision) return;
          if (phase === 'processing') void run(new Blob(chunks,{type:format}),current);
          else discardRecording('Die Aufnahme wurde unterbrochen.');
        };
        rec.onerror = () => { if (current === revision) discardRecording('Die Aufnahme wurde unterbrochen.'); };
        rec.start();
        return rec;
      } catch {
        if (rec) {
          rec.onstop = rec.onerror = rec.ondataavailable = null;
          if (rec.state === 'recording') rec.stop();
        }
      }
    }
    return null;
  }

  async function start(followup = false) {
    stopWakeListener();
    if (!followup) {
      wakeTurn = false;
      conversationProfile = profileId;
      openedQuestions.clear();
    }
    const current = ++revision;
    takingReply = awaitingReply;
    openedAutomatically = followup;
    replyHint = '';
    automatic = readVoiceAutoSend();
    stopOutput();
    if (!awaitingReply && !crateList) conversationDay = selectedDay;
    if (!takingReply) clearToast();
    phase = 'starting';
    if (followup) timer = setTimeout(() => {
      if (current === revision && phase === 'starting') discardRecording('Das Mikrofon war nicht rechtzeitig bereit.');
    }, 8000);
    try {
      // Resume during the gesture so that later asynchronous speech can play in WebView2.
      const device = audioContext ??= new AudioContext();
      await device.resume();
      if (current !== revision) return;
      const config = await voiceRequest<{configured:boolean}>('config');
      if (current !== revision) return;
      if (!config.configured) {
        releaseInput();
        phase = 'ready';
        void device.suspend().catch(() => {});
        notify('Hinterlege unter Einstellungen → Sprachsteuerung deinen OpenAI-API-Schlüssel.', 'info');
        return;
      }
      const drain = speakerQuietAt - performance.now();
      if (drain > 0) {
        await new Promise<void>(resolve => setTimeout(resolve, drain));
        if (current !== revision) return;
      }
      const audio = await openVoiceMicrophone();
      if (current !== revision || !sameConversation()) {
        audio.getTracks().forEach(track => track.stop());
        if (current === revision) cancel();
        return;
      }
      stream = audio;
      if (!followup && !awaitingReply && readVoiceLive() && typeof RTCPeerConnection !== 'undefined') {
        const sessionLive = live = new AbortController();
        automatic = false;
        inputNode = device.createMediaStreamSource(audio);
        measure(inputNode, false);
        await connectLive(audio, device, sessionLive.signal, {
          ready() {
            phase = 'listening';
            notify('GPT-Live hört zu. Zum Beenden erneut tippen.', 'info');
          },
          stop(reason) { cancel(); notify(reason, 'info'); },
          async command(liveTranscript) {
            if (sessionLive.signal.aborted || !sameConversation()) return '';
            liveFeedback = '';
            await run({liveTranscript}, ++revision);
            if (sessionLive.signal.aborted) return '';
            phase = 'listening';
            return liveFeedback || 'Keine Aktion bestätigt.';
          }
        });
        return;
      }
      const preferPcm = /^Linux/i.test(navigator.platform);
      if (!preferPcm) recorder = startEncodedRecording(audio, current);
      if (!recorder) {
        const setup = pcmSetup = new AbortController();
        try {
          const capture = await recordPcmCommand(setup, device, audio);
          if (current !== revision || !sameConversation()) {
            capture.stop();
            if (current === revision) cancel();
            return;
          }
          if (capture.signal.aborted) throw new Error('Die Mikrofonaufnahme wurde unterbrochen.');
          pcmCapture = capture;
          capture.signal.addEventListener('abort', pcmInputLost, {once:true});
          inputNode = capture.source;
        } catch (e) {
          if (current !== revision) return;
          if (setup.signal.aborted) throw e;
          setup.abort();
          if (preferPcm) recorder = startEncodedRecording(audio, current);
          if (!recorder) throw new Error('Das Mikrofon ist erreichbar, aber die Audioaufnahme konnte nicht gestartet werden.');
        } finally {
          if (pcmSetup === setup) pcmSetup = null;
        }
      }
      clearTimeout(timer);
      if (recorder) {
        inputNode = device.createMediaStreamSource(audio);
        for (const track of audio.getAudioTracks()) {
          track.onended = () => { if (current === revision) discardRecording('Die Mikrofonaufnahme wurde unterbrochen.'); };
        }
      }
      if (!inputNode) throw new Error('Das Mikrofon ist nicht verfügbar.');
      measure(inputNode, false);
      await monitorInput(device, inputNode, current);
      if (current === revision && (pcmCapture || recorder?.state === 'recording')) phase = 'listening';
    } catch (e) {
      if (current !== revision) return;
      if (live) {
        cancel();
        notify((e instanceof Error ? e.message : String(e)) + ' Einzelaufnahme unter Einstellungen → Sprachsteuerung möglich.', 'error');
        return;
      }
      releaseInput(); phase = 'ready';
      void audioContext?.suspend().catch(() => {});
      const message = e instanceof Error ? e.message : String(e);
      if (awaitingReply) replyHint = message;
      else notify(message, 'error');
    }
  }
  function finishRecording() {
    if (pcmCapture) {
      const capture = pcmCapture;
      pcmCapture = null;
      capture.signal.removeEventListener('abort', pcmInputLost);
      clearTimeout(timer);
      detector?.stop();
      try {
        if (!sameConversation()) {
          capture.stop(); cancel(); return;
        }
        void run(capture.finish(), revision);
      } catch {
        capture.stop();
        discardRecording('Die Aufnahme wurde unterbrochen.');
      }
    } else if (recorder?.state === 'recording') {
      clearTimeout(timer);
      detector?.stop();
      phase = 'processing';
      recorder.stop();
    }
  }
  function discardRecording(message: string) {
    const keepQuestion = takingReply && awaitingReply;
    revision++;
    releaseInput();
    phase = 'ready';
    wakeTurn = false;
    void audioContext?.suspend().catch(() => {});
    if (keepQuestion) replyHint = message;
    else notify(message, 'info');
  }
  function toggle() {
    if (live) { cancel(); return; }
    if (phase === 'listening') finishRecording();
    else if (phase === 'starting' || phase === 'processing') cancel();
    else if (phase !== 'acting') void start();
  }
  function leaveDashboard() {
    dashboardVisible = false;
    stopWakeListener();
    cancel();
  }
  beforeNavigate(() => { navigating = true; leaveDashboard(); });
  afterNavigate(() => {
    navigating = false;
    if (session && getStoredToken() === session && !document.hidden) dashboardVisible = true;
  });
  onMount(() => {
    session = getStoredToken();
    const preferenceChanged = () => {
      wakeEnabled = isDesktop() && readWakeWordEnabled(profileId);
      if (!wakeEnabled) {
        stopWakeListener();
        if (wakeTurn) cancel();
      }
    };
    const sessionChanged = () => {
      if (getStoredToken() !== session) { session = null; leaveDashboard(); }
    };
    const hidden = () => {
      if (document.hidden) leaveDashboard();
      else if (!navigating && session && getStoredToken() === session) { preferenceChanged(); dashboardVisible = true; }
    };
    const storageChanged = (event: StorageEvent) => {
      if (event.key === 'dashbo_token' || event.key === null) sessionChanged();
      if (event.key === 'dashbo_voice_wake_word:' + profileId || event.key === null) preferenceChanged();
    };
    hidden();
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && (phase !== 'ready' || awaitingReply) && (live || phase !== 'acting') && !document.querySelector('dialog:modal')) {
        event.preventDefault(); cancel();
      }
    };
    document.addEventListener('visibilitychange', hidden);
    document.addEventListener('keydown', escape);
    window.addEventListener('storage', storageChanged);
    window.addEventListener('dashbo:session-changed', sessionChanged);
    window.addEventListener(wakeWordPreferenceEvent, preferenceChanged);
    return () => {
      document.removeEventListener('visibilitychange',hidden);
      document.removeEventListener('keydown',escape);
      window.removeEventListener('storage',storageChanged);
      window.removeEventListener('dashbo:session-changed',sessionChanged);
      window.removeEventListener(wakeWordPreferenceEvent,preferenceChanged);
      leaveDashboard();
    };
  });
</script>

<MicrophoneButton live={!!live} {toggle} {phase} {waveLine} {automatic} {pauseProgress} followup={awaitingReply || Boolean(crateList)}
  responding={Boolean(!live && (calendarPrompt || awaitingReply) && (toastText || calendarPrompt?.message) &&
    (phase === 'speaking' || phase === 'ready' || (takingReply && (phase === 'starting' || phase === 'listening'))))}>
  <VoiceResponse prompt={hueDialog ?? calendarPrompt} choiceLabel={hueDialog ? 'Hue-Ziel auswählen' : 'Auswahl zum Termin'}
    text={toastText} variant={toastVariant} audioFailed={toastAudioFailed}
    binary={binaryClarification} albums={offered?.items ?? []} {phase} {replyHint} {waveLine}
    chooseAlbum={pickOffer} chooseCalendar={huePrompt ? pickHue : answerCalendarPrompt} answer={answerClarification} record={toggle} close={cancel} />
</MicrophoneButton>
<div use:portal class="voice-status">
  {#if toastText && (live || (!awaitingReply && !calendarPrompt))}
    <p class="voice-gradient" role="status" aria-live="polite" aria-atomic="true" data-voice-toast={toastVariant}>{toastText}{#if toastAudioFailed}<small>Sprachausgabe nicht verfügbar.</small>{/if}</p>
  {/if}
</div>

<style>
  .voice-status { position: fixed; left: 50%; bottom: calc(max(12px,env(safe-area-inset-bottom)) + 88px); transform: translateX(-50%); width: max-content; max-width: min(440px, 88vw); z-index: 210; pointer-events: none; }
  .voice-status p { margin: 0; padding: 12px 18px; border: 0; border-radius: 16px; color: #f5f5f5; box-shadow: 0 10px 32px #0006; font-size: 14px; font-weight: 300; line-height: 1.4; overflow-wrap: anywhere; }
  .voice-status p[data-voice-toast=error] { box-shadow: inset 2px 0 0 #ff8a8a, 0 10px 32px #0006; }
  .voice-status small { display: block; margin-top: 3px; color: #ffffffa0; }
  @media (max-width: 720px) { .voice-status { left: max(12px,env(safe-area-inset-left)); transform: none; max-width: calc(100vw - 172px); } }
</style>
