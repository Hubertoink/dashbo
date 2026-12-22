<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { isDesktop } from '$lib/desktop';
  import { voiceRequest } from '$lib/api';
  import { settingsDraft } from '$lib/settingsDraft';
  import { liveVoices, readLiveVoice, saveLiveVoice, readVoiceLive, saveVoiceLive, readVoiceAutoSend, saveVoiceAutoSend } from '$lib/voicePreferences';
  import WakeWordSettings from './WakeWordSettings.svelte';
  import MicrophoneSettings from './MicrophoneSettings.svelte';

  export let profileId: string;

  type Status = 'verified' | 'invalid' | 'forbidden' | 'unavailable';
  type Verification = { status: Status; message: string; checkedAt: string };
  type Config = { configured: boolean; verification: Verification | null };
  type SaveResult = (Config & {saved:true; warning?:string}) | {saved:false; attempt:Verification};
  const draft = settingsDraft();
  const labels: Record<Status,string> = {
    verified:'Verbindung bestätigt', invalid:'Schlüssel ungültig', forbidden:'Zugriff eingeschränkt', unavailable:'Zurzeit nicht prüfbar'
  };
  let key = '', remove = false, ready = false, writing = false, checking = false, revision = 0, error = '';
  let config: Config = {configured:false, verification:null};
  let attempt: Verification | null = null;
  let checkFailed = false;
  let initialVoice = 'nuri', voice = 'nuri';
  let initialLive = true, live = true;
  let initialAutoSend = true, autoSend = true, preferenceLoaded = false;
  $: display = attempt ?? (checkFailed ? null : config.verification);

  async function load() {
    try {
      config = await voiceRequest<Config>('config');
      ready = true;
      error = '';
    } catch (e) { error = e instanceof Error ? e.message : String(e); }
  }
  onMount(() => {
    initialVoice = readLiveVoice();
    voice = draft.hydrate('live-voice', initialVoice);
    initialLive = readVoiceLive();
    live = draft.hydrate('voice-live', initialLive);
    initialAutoSend = readVoiceAutoSend();
    autoSend = draft.hydrate('voice-auto-send', initialAutoSend);
    preferenceLoaded = true;
    void load();
  });
  $: if (preferenceLoaded) draft.track('live-voice', 'Live-Stimme', initialVoice, voice, saveLiveVoice);
  $: if (preferenceLoaded) draft.track('voice-live', 'GPT-Live-1.2', initialLive, live, saveVoiceLive);
  $: if (preferenceLoaded) draft.track('voice-auto-send', 'Nach Sprechpause automatisch senden',
    initialAutoSend, autoSend, saveVoiceAutoSend);
  $: if (ready) draft.track('voice-key', 'OpenAI-Sprachsteuerung', revision,
    key.trim() || remove ? revision + 1 : revision, commit);

  onDestroy(() => {
    draft.forget('voice-key');
    draft.forget('voice-auto-send');
  });

  async function checkSaved() {
    checking = true;
    error = '';
    try {
      config = await voiceRequest<Config>('check', {method:'POST'});
      checkFailed = false;
    } catch (e) {
      checkFailed = true;
      error = e instanceof Error ? e.message : String(e);
    } finally { checking = false; }
  }
  async function commit(version: number) {
    writing = true;
    error = '';
    try {
      const result = await voiceRequest<SaveResult>('config', {
        method:'PUT', body:JSON.stringify({key: remove ? '' : key.trim()})
      });
      if (!result.saved) {
        attempt = result.attempt;
        throw new Error(result.attempt.message);
      }
      config = result;
      revision = version;
      attempt = null; checkFailed = false; key = ''; remove = false;
      error = result.warning ?? '';
    } finally { writing = false; }
  }
</script>

<section class="mb-8" id="sprachsteuerung">
  <h2 class="mb-4 text-lg font-semibold text-white/90">Sprachsteuerung</h2>
  <div class="space-y-3 rounded-xl border border-white/10 bg-white/5 p-4">
    <div class="flex flex-wrap items-center justify-between gap-2"><strong class="text-sm">OpenAI</strong>
      <span aria-live="polite">
        {#if ready && (config.configured || display || writing)}
          <span class="chip" class:verified={!checking && !writing && display?.status === 'verified'}
            class:invalid={!checking && !writing && display?.status === 'invalid'}
            title={display && !checking && !writing ? display.message + ' ' + new Date(display.checkedAt).toLocaleString('de-DE') : undefined}>
            {#if !checking && !writing && display?.status === 'verified'}
              <svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8 3 3 7-7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>
            {:else}<i aria-hidden="true"></i>{/if}
            {checking || (writing && !remove) ? 'Verbindung wird geprüft …' : writing ? 'Wird entfernt …' : display ? labels[display.status] : checkFailed ? 'Prüfung fehlgeschlagen' : 'Noch nicht geprüft'}
          </span>
        {/if}
      </span>
    </div>
    <p class="text-xs leading-relaxed text-white/65">Im Live-Gespräch kannst du die KI unterbrechen und direkt antworten. Bei einer Einzelaufnahme öffnet sich das Mikrofon nach einer Rückfrage erneut. OpenAI verarbeitet deine Aufnahme, den Sprachauftrag, den Antworttext und zur Zuordnung die Namen der Kalenderpersonen und Kategorien. Die Antwort hörst du mit einer KI-generierten Stimme von OpenAI.</p>
    <MicrophoneSettings />
    <label class="auto-send">
      <span>
        <span class="block text-sm font-medium">Live-Gespräch mit GPT-Live-1.2</span>
        <span class="block text-xs leading-relaxed text-white/65">Ein Tipp aufs Mikrofon startet das Gespräch mit der KI-Stimme. Audio wird bis zum nächsten Tipp oder 60 Sekunden Inaktivität an OpenAI übertragen. Das Aktivierungswort startet weiterhin eine Einzelaufnahme.</span>
      </span>
      <input type="checkbox" role="switch" disabled={!preferenceLoaded} bind:checked={live} class="peer sr-only" />
      <span aria-hidden="true" class="switch-track peer-focus-visible:outline"></span>
    </label>
    {#if live}
      <label class="grid gap-1 text-sm font-medium">
        Stimme für Live-Gespräche
        <select bind:value={voice} disabled={!preferenceLoaded} class="w-full">
          {#each Object.entries(liveVoices) as [id, name]}
            <option value={id} class="bg-neutral-900 text-white">{name}</option>
          {/each}
        </select>
        <span class="text-xs font-normal text-white/65">Die Stimme wechselt beim nächsten Gespräch.</span>
      </label>
    {/if}
    <label class="auto-send">
      <span>
        <span id="voice-auto-send-label" class="block text-sm font-medium">Einzelaufnahme nach Sprechpause automatisch senden</span>
        <span id="voice-auto-send-help" class="block text-xs leading-relaxed text-white/65">Wenn aktiviert, wird die Aufnahme nach 1,5 Sekunden Sprechpause gesendet. Mit einem weiteren Tipp auf das Mikrofon kannst du sie jederzeit selbst senden.</span>
      </span>
      <input type="checkbox" role="switch" aria-labelledby="voice-auto-send-label" aria-describedby="voice-auto-send-help"
        disabled={!preferenceLoaded} bind:checked={autoSend} class="peer sr-only" />
      <span aria-hidden="true" class="switch-track peer-focus-visible:outline"></span>
    </label>
    {#if ready}
      <label class="grid gap-1 text-xs text-white/75">OpenAI-API-Schlüssel
        <input type="password" autocomplete="off" disabled={writing || checking || remove} bind:value={key}
          on:input={() => { attempt = null; error = ''; }}
          placeholder={config.configured ? 'Neuen Schlüssel einsetzen' : 'API-Schlüssel eingeben'} class="rounded-lg border-white/15 bg-white/5 text-sm" />
      </label>
      {#if display && display.status !== 'verified' && !checking}
        <p class="text-xs leading-relaxed text-amber-200" role="status">{attempt ? 'Eingegebener Schlüssel: ' : ''}{display.message}</p>
      {/if}
      {#if error}<p class="text-xs text-amber-200" role="status">{error}</p>{/if}
      {#if config.configured}<div class="flex flex-wrap items-center justify-between gap-3">
        <button type="button" class="check" disabled={writing || checking || !!key.trim() || remove} on:click={checkSaved}>Verbindung prüfen</button>
        <label class="flex items-center gap-2 text-xs"><input type="checkbox" disabled={writing || checking} bind:checked={remove} on:change={() => {attempt = null;}} /> Gespeicherten Schlüssel entfernen</label>
      </div>{/if}
      <p class="text-xs leading-relaxed text-white/55">Beim Speichern prüft Dashbo den Zugriff auf die Modellinformationen. {isDesktop() ? 'Der Schlüssel liegt für dieses Dashbo-Profil im Schlüsselspeicher des Betriebssystems.' : 'Dashbo speichert deinen Schlüssel verschlüsselt auf dem Server für dein Benutzerkonto. Die Nutzung wird über dein OpenAI-Konto abgerechnet.'}
        <a class="underline" href="https://platform.openai.com/api-keys" rel="noopener noreferrer" target="_blank">API-Schlüssel verwalten ↗</a></p>
    {:else if error}<p role="status">{error} <button type="button" class="underline" on:click={load}>Erneut laden</button></p>{/if}
  </div>
  {#if isDesktop()}<WakeWordSettings {profileId} needsApiKey={ready && !config.configured} />{/if}
</section>
<style>
  .auto-send { display:flex; align-items:center; justify-content:space-between; gap:1rem; min-height:44px; cursor:pointer; }
  .switch-track { display:flex; align-items:center; flex:none; width:44px; height:24px; padding:2px; border-radius:20px; background:#ffffff33; outline-offset:3px; }
  .switch-track::before { content:''; width:20px; height:20px; border-radius:50%; background:white; }
  .auto-send input:checked + .switch-track { justify-content:flex-end; background:var(--dashbo-accent); }
  .chip { display:inline-flex; align-items:center; gap:.3rem; padding:.15rem .5rem; border:1px solid #ffffff26; border-radius:99px; font-size:.69rem; line-height:1.35; color:#d5d9de; background:#ffffff0b; }
  .chip i { width:5px; height:5px; border-radius:50%; background:currentColor; }
  .chip.verified { color:#b5edce; background:#2b7c493d; border-color:#79d7a24a; }
  .chip.invalid { color:#ffbcb3; background:#af403024; border-color:#f59e8c52; }
  .check { font-size:.78rem; min-height:2rem; border:1px solid #ffffff32; border-radius:.5rem; padding:.3rem .7rem; }
  .check:hover:enabled, .check:focus-visible { border-color:var(--dashbo-accent-light,#9edbc7); }
  .check:disabled { opacity:.5; }
</style>
