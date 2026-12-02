<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { settingsDraft } from '$lib/settingsDraft';
  import { readWakeWordEnabled, saveWakeWordEnabled } from '$lib/voicePreferences';
  import { deleteWakeWord, getWakeWordStatus, recordWakeWordSample, trainWakeWord, type WakeWordStatus } from '$lib/wakeWord';

  export let profileId: string;
  export let needsApiKey: boolean;
  const draft = settingsDraft();
  const draftState = draft.state;
  const draftKey = 'wake-word-enabled:' + profileId;
  let status: WakeWordStatus | null = null;
  let saved = false, enabled = false, mounted = false, busy = false;
  let dialog: HTMLDialogElement;
  let mode: 'train' | 'delete' = 'train';
  let samples: Int16Array[] = [];
  let capture: AbortController | null = null;
  let recording = false;
  let error = '', dialogError = '';
  const message = (e: unknown) => e instanceof Error ? e.message : String(e);

  async function load() {
    error = '';
    try {
      const current = await getWakeWordStatus();
      if (!mounted) return;
      status = current;
      saved = current.trained && readWakeWordEnabled(profileId);
      enabled = draft.hydrate(draftKey, saved);
    } catch (e) { if (mounted) error = message(e); }
  }

  function persist(value: boolean) {
    saveWakeWordEnabled(profileId, value);
    saved = value;
  }
  $: if (status) draft.track(draftKey, 'Aktivierungswort „Dashbow“', saved, enabled, persist);

  function releaseSamples() {
    capture?.abort();
    capture = null;
    recording = false;
    for (const sample of samples) sample.fill(0);
    samples = [];
  }

  onMount(() => {
    mounted = true;
    void load();
    const hide = () => {
      if (document.hidden && capture) {
        capture.abort();
        dialogError = 'Die Aufnahme wurde unterbrochen. Versuche es erneut.';
      }
    };
    document.addEventListener('visibilitychange', hide);
    return () => {
      mounted = false;
      document.removeEventListener('visibilitychange', hide);
      releaseSamples();
    };
  });

  async function open(next: typeof mode) {
    releaseSamples();
    dialogError = '';
    mode = next;
    await tick();
    dialog.showModal();
  }

  async function record() {
    if (busy || capture || samples.length >= 8) return;
    const controller = new AbortController();
    capture = controller;
    dialogError = '';
    try {
      const sample = await recordWakeWordSample(controller.signal, () => {
        if (!controller.signal.aborted) recording = true;
      });
      if (controller.signal.aborted) sample.fill(0);
      else samples = [...samples, sample];
    } catch (e) {
      if (!controller.signal.aborted) dialogError = message(e);
    } finally {
      if (controller === capture) { capture = null; recording = false; }
    }
  }

  function undoSample() {
    samples.at(-1)?.fill(0);
    samples = samples.slice(0, -1);
  }

  async function submit() {
    if (busy || capture) return;
    busy = true;
    dialogError = '';
    try {
      if (mode === 'train') {
        if (samples.length < 3 || samples.length > 8) return;
        // A missing model must require a fresh opt-in, even after a manual data restore.
        if (!status?.trained && readWakeWordEnabled(profileId)) persist(false);
        status = await trainWakeWord(samples);
      } else {
        if (readWakeWordEnabled(profileId)) persist(false);
        draft.forget(draftKey);
        enabled = saved = false;
        status = await deleteWakeWord();
      }
      if (mounted) dialog.close();
    } catch (e) { if (mounted) dialogError = message(e); }
    finally { busy = false; }
  }
</script>

<div class="wake-card mt-3 rounded-xl border border-white/10 bg-white/5 p-4">
  <div class="heading">
    <h3 class="text-sm font-semibold">Aktivierungswort „Dashbow“</h3>
    {#if status}<span class="badge" aria-live="polite">
      {#if !status.trained}Noch nicht eingelernt
      {:else if !saved}Eingelernt · Aus
      {:else if needsApiKey}Eingelernt · Schlüssel fehlt
      {:else}Eingelernt · Eingeschaltet{/if}
    </span>{/if}
  </div>
  <label class="wake-toggle">
    <span>
      <span class="block text-sm font-medium" id="wake-label">Mit „Dashbow“ zuhören</span>
      <span id="wake-help" class="block text-xs leading-relaxed text-white/65">Bei geöffnetem Dashboard prüft das Mikrofon das Aktivierungswort lokal. Erst den anschließenden Sprachauftrag verarbeitet OpenAI.</span>
    </span>
    <input class="sr-only" type="checkbox" role="switch" aria-labelledby="wake-label" aria-describedby="wake-help"
      bind:checked={enabled} disabled={!status?.trained || $draftState.saving} />
    <span class="switch" aria-hidden="true"></span>
  </label>
  {#if needsApiKey}
    <p class="text-xs leading-relaxed text-white/65">Du kannst „Dashbow“ schon einlernen. Zum Starten von Sprachaufträgen hinterlege oben deinen OpenAI-Schlüssel.</p>
  {/if}
  {#if status}
    <div class="actions">
      <button class="action" disabled={$draftState.saving} type="button" on:click={() => open('train')}>{status.trained ? 'Neu einlernen' : 'Stimme einlernen'}</button>
      {#if status.trained}
        <button class="action" disabled={$draftState.saving} type="button" on:click={() => open('delete')}>Sprachmuster löschen</button>
        <span class="text-xs text-white/55">Aus {status.sampleCount} Aufnahmen gelernt</span>
      {/if}
    </div>
  {:else if error}
    <p role="status" class="error">{error} <button type="button" class="underline" on:click={load}>Erneut laden</button></p>
  {:else}<p role="status" class="text-xs text-white/60">Sprachmuster wird geladen …</p>{/if}
</div>

<dialog bind:this={dialog} aria-labelledby="wake-dialog-title" aria-describedby="wake-dialog-help"
  on:cancel={(e) => { if (busy) e.preventDefault(); else capture?.abort(); }} on:close={releaseSamples}>
  <h3 id="wake-dialog-title">{mode === 'delete' ? 'Sprachmuster löschen?' : '„Dashbow“ einlernen'}</h3>
  {#if mode === 'train'}
    <p id="wake-dialog-help">Sprich „Dashbow“ drei- bis achtmal aus deinem üblichen Abstand zum Mikrofon. Starte jede Aufnahme einzeln und sag das Wort einmal. Variiere dein Sprechtempo ein wenig. Dein Sprachmuster bleibt in diesem Profil auf diesem Gerät.</p>
    <div class="samples" aria-hidden="true">{#each Array(8) as _, i}<span class:filled={i < samples.length}></span>{/each}</div>
    <p role="status" aria-live="polite" class="progress-label">
      {#if capture}{recording ? 'Mikrofon nimmt auf. Sprich jetzt „Dashbow“.' : 'Mikrofon wird geöffnet …'}
      {:else if busy}Sprachmuster wird erstellt …
      {:else}{samples.length} von 8 Aufnahmen · {samples.length < 3 ? 'Mindestens 3 erforderlich' : 'Bereit zum Einlernen'}{/if}
    </p>
    <div class="actions">
      {#if capture}<button class="action" type="button" on:click={() => capture?.abort()}>Aufnahme abbrechen</button>
      {:else}<button class="action" type="button" disabled={busy || samples.length >= 8} on:click={record}>Aufnahme starten</button>{/if}
      {#if samples.length}<button class="text-action" type="button" disabled={!!capture || busy} on:click={undoSample}>Letzte verwerfen</button>{/if}
    </div>
  {:else}
    <p id="wake-dialog-help">Das Sprachmuster für „Dashbow“ wird aus diesem Profil gelöscht und die Aktivierung per Sprache ausgeschaltet. Du kannst deine Stimme später neu einlernen.</p>
  {/if}
  {#if dialogError}<p class="error" role="alert">{dialogError}</p>{/if}
  <footer>
    <button class="action" type="button" disabled={busy} on:click={() => { capture?.abort(); dialog.close(); }}>Abbrechen</button>
    <button class="action dashbo-primary" type="button" disabled={busy || !!capture || (mode === 'train' && samples.length < 3)}
      on:click={submit}>{mode === 'delete' ? 'Sprachmuster löschen' : 'Einlernen abschließen'}</button>
  </footer>
</dialog>

<style>
  .wake-card { display:grid; gap:.9rem; }
  .heading,.wake-toggle,.actions,footer { display:flex; align-items:center; gap:.65rem; }
  .heading,.wake-toggle { justify-content:space-between; }
  .heading,.actions { flex-wrap:wrap; }
  .badge { color:#d5d9de; font-size:.7rem; border:1px solid #ffffff26; background:#ffffff0b; border-radius:1rem; padding:.12rem .5rem; }
  .wake-toggle { min-height:44px; cursor:pointer; }
  .switch { display:flex; align-items:center; flex:none; width:44px; height:24px; padding:2px; border-radius:1rem; background:#ffffff33; }
  .switch::before { content:''; width:20px; height:20px; background:white; border-radius:100%; }
  .wake-toggle input:checked + .switch { justify-content:flex-end; background:var(--dashbo-accent); }
  .wake-toggle input:focus-visible + .switch { outline:2px solid currentColor; outline-offset:3px; }
  .wake-toggle input:disabled + .switch,.action:disabled,.text-action:disabled { opacity:.45; }
  .action,.text-action { min-height:44px; font-size:.82rem; padding:.4rem .8rem; }
  .action { border:1px solid #ffffff37; border-radius:.6rem; }
  .action:hover:enabled,.action:focus-visible,.text-action:focus-visible { outline:1px solid var(--dashbo-accent-light,#91d3bc); }
  .text-action { text-decoration:underline; text-underline-offset:3px; }
  dialog { margin:auto; width:min(28rem,calc(100vw - 2rem)); max-height:calc(100dvh - 2rem); overflow:auto; background:#24272a; color:white; border:1px solid #ffffff30; border-radius:1.15rem; padding:clamp(1.1rem,4vw,1.6rem); box-shadow:0 12px 50px #0006; }
  dialog::backdrop { background:#080a0c99; }
  dialog h3 { margin:0 0 .65rem; font-size:1.15rem; font-weight:600; }
  dialog p { color:#d1d4d7; line-height:1.5; font-size:.87rem; }
  .samples { display:flex; gap:4px; margin:1.15rem 0 .4rem; }
  .samples span { flex:1; height:5px; background:#ffffff28; border-radius:3px; }
  .samples .filled { background:var(--dashbo-accent-light,#91d3bc); }
  .progress-label { margin-bottom:.65rem; }
  .error { margin-top:.5rem; font-size:.8rem; color:#ffd2af; }
  footer { margin-top:1.3rem; justify-content:flex-end; flex-wrap:wrap; }
</style>
