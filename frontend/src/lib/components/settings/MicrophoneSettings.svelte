<script lang="ts">
  import { onMount } from 'svelte';
  import { settingsDraft } from '$lib/settingsDraft';
  import { openVoiceMicrophone, readVoiceMicrophone, saveVoiceMicrophone } from '$lib/voiceMicrophone';

  const draft = settingsDraft();
  const segments = 20;
  let initial = '', selected = '', mounted = false, available = false;
  let devices: MediaDeviceInfo[] = [];
  let namesAvailable = false;
  let phase: 'idle' | 'opening' | 'testing' = 'idle';
  let error = '', level = 0, revision = 0, listRevision = 0;
  let context: AudioContext | undefined;
  let stream: MediaStream | undefined;
  let timer: ReturnType<typeof setInterval>;

  $: if (mounted) draft.track('voice-microphone', 'Mikrofon', initial, selected, saveVoiceMicrophone);

  async function refreshDevices() {
    const current = ++listRevision;
    try {
      const inputs = await navigator.mediaDevices.enumerateDevices();
      if (mounted && current === listRevision) {
        namesAvailable = inputs.some(d => d.kind === 'audioinput' && d.label);
        devices = inputs.filter(d => d.kind === 'audioinput' && d.deviceId && d.deviceId !== 'default');
      }
    } catch { /* The system default can still be tested when enumeration is restricted. */ }
  }

  function stopTest() {
    revision++;
    clearInterval(timer);
    stream?.getTracks().forEach(track => track.stop());
    stream = undefined;
    if (context) void context.close().catch(() => {});
    context = undefined;
    phase = 'idle';
    level = 0;
  }

  async function startTest() {
    stopTest();
    const current = revision;
    phase = 'opening';
    error = '';
    try {
      const audio = context = new AudioContext();
      const resumed = audio.resume();
      const [input] = await Promise.all([openVoiceMicrophone(selected).then(input => {
        if (current === revision) stream = input;
        else input.getTracks().forEach(track => track.stop());
        return input;
      }), resumed]);
      if (current !== revision) return;
      for (const track of input.getAudioTracks()) {
        track.onended = () => {
          if (current !== revision) return;
          stopTest();
          error = 'Die Verbindung zum Mikrofon wurde unterbrochen.';
          void refreshDevices();
        };
      }
      const meter = audio.createAnalyser();
      meter.fftSize = 2048;
      audio.createMediaStreamSource(input).connect(meter);
      const samples = new Float32Array(meter.fftSize);
      timer = setInterval(() => {
        meter.getFloatTimeDomainData(samples);
        let energy = 0;
        for (const sample of samples) energy += sample * sample;
        const db = 10 * Math.log10(energy / samples.length);
        level = Math.round(segments * Math.max(0, Math.min(1, (db + 60) / 60)));
      }, 75);
      phase = 'testing';
      void refreshDevices();
    } catch (e) {
      if (current !== revision) return;
      stopTest();
      error = e instanceof Error ? e.message : 'Der Mikrofontest konnte nicht gestartet werden.';
    }
  }

  function selectInput(deviceId: string) {
    selected = deviceId;
    error = '';
    if (phase !== 'idle') void startTest();
  }

  onMount(() => {
    initial = readVoiceMicrophone();
    selected = draft.hydrate('voice-microphone', initial);
    mounted = true;
    const media = navigator.mediaDevices;
    available = typeof media?.getUserMedia === 'function' && typeof AudioContext === 'function';
    if (media) void refreshDevices();
    const onVisibilityChange = () => { if (document.hidden) stopTest(); };
    media?.addEventListener?.('devicechange', refreshDevices);
    document.addEventListener('visibilitychange', onVisibilityChange);
    return () => {
      mounted = false;
      stopTest();
      media?.removeEventListener?.('devicechange', refreshDevices);
      document.removeEventListener('visibilitychange', onVisibilityChange);
      draft.forget('voice-microphone');
    };
  });
</script>

<div class="grid gap-2">
  <label for="voice-microphone" class="text-sm font-medium">Mikrofon</label>
  <div class="controls">
    <div class="picker"><select id="voice-microphone" value={selected} on:change={e => selectInput(e.currentTarget.value)}
      class="min-w-0 rounded-lg border-white/15 bg-white/5 text-sm">
      <option value="">Systemstandard</option>
      {#each devices as device, i (device.deviceId)}
        <option value={device.deviceId}>{device.label || 'Mikrofon ' + (i + 1)}</option>
      {/each}
      {#if selected && !devices.some(device => device.deviceId === selected)}
        <option value={selected}>Gespeichertes Mikrofon</option>
      {/if}
    </select><svg aria-hidden="true" viewBox="0 0 16 16" width="14" height="14"><path d="m4 6 4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.5"/></svg></div>
    <button type="button" class="check" disabled={!available}
      on:click={() => phase === 'idle' ? startTest() : stopTest()}>
      {phase === 'idle' ? 'Mikrofon testen' : 'Test beenden'}
    </button>
  </div>
  <div class="flex items-center gap-3">
    <span id="input-level-label" class="text-xs text-white/75">Eingangspegel</span>
    <div class="meter" role="meter" aria-labelledby="input-level-label" aria-valuemin="0"
      aria-valuemax={segments} aria-valuenow={level}>
      {#each Array(segments) as _, i}
        <span class:lit={i < level} aria-hidden="true"></span>
      {/each}
    </div>
  </div>
  <p role="status" class="text-xs leading-relaxed text-white/65" class:text-amber-200={!!error}>
    {#if error}{error}
    {:else if !available}Der Mikrofontest ist hier nicht verfügbar.
    {:else if phase === 'opening'}Mikrofon wird geöffnet …
    {:else if phase === 'testing'}Sprich ins Mikrofon und beobachte den Pegel.
    {:else if !namesAvailable}Starte den lokalen Mikrofontest, um den Zugriff zu erlauben und die Gerätenamen zu sehen.
    {:else}Der Mikrofontest läuft lokal auf diesem Gerät.{/if}
  </p>
</div>

<style>
  .controls { display:flex; flex-wrap:wrap; gap:.5rem; }
  .picker { position:relative; flex:1 1 13rem; min-width:0; }
  .picker select { width:100%; background-image:none; padding-right:1.75rem !important; text-overflow:ellipsis; }
  .picker svg { position:absolute; right:.5rem; top:50%; transform:translateY(-50%); pointer-events:none; }
  option { background:#171717; color:white; }
  .check { border:1px solid #ffffff40; border-radius:2rem; font-size:.78rem; padding:.4rem .8rem; }
  .check:disabled { opacity:.5; }
  .meter { display:flex; flex:1; gap:3px; }
  .meter span { flex:1; min-width:0; height:.5rem; border-radius:2px; background:#ffffff26; }
  .meter .lit { background:#87dbbc; }
  .meter .lit:nth-last-child(-n+4) { background:#efc771; }
  .meter .lit:last-child { background:#f69282; }
</style>
