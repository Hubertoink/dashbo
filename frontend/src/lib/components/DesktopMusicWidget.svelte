<script lang="ts">
  import { tick } from 'svelte';
  import ExpandIcon from './ExpandIcon.svelte';
  import { connectionMessage, coverArt, musoPlayback, outputs, selectOutput, setVolume, transport, volume, type Output } from '$lib/stores/muso';

  import MusoAlbumPicker from './MusoAlbumPicker.svelte';
  let picking = false;
  let albumButton: HTMLButtonElement;

  export let onlyWhenPlaying = false;

  let busy = false;
  let error = '';
  let controlsOpen = false;
  let choosingDevice = false;
  let deviceButton: HTMLButtonElement;
  let picker: HTMLDivElement;
  let queuedGain: number | null = null;
  let volumeWrite: Promise<void> | null = null;
  let volumeIntent = 0;
  let loading: 'devices' | 'output' | null = null;
  let audioError = '';
  let revision = 0;
  let committedLevel: number | null = null;
  let toggle: HTMLButtonElement;
  let optionsPanel: HTMLDivElement;
  let launchButton: HTMLButtonElement;
  let level: number | null = null;
  let rooms: Output[] = [];

  $: outputId = $musoPlayback?.output ?? null;
  $: deviceName = $musoPlayback?.outputName || rooms.find((room) => room.id === outputId)?.name
    || (outputId == null ? 'Dieser Computer' : 'Aktueller Lautsprecher');
  $: devices = [
    { id: null, name: 'Dieser Computer' },
    ...(outputId != null && !rooms.some((room) => room.id === outputId) ? [{ id: outputId, name: deviceName }] : []),
    ...rooms
  ];
  $: playing = $musoPlayback?.playback === 'playing';
  $: record = $musoPlayback?.album || $musoPlayback?.title;
  $: artist = $musoPlayback?.albumArtist || $musoPlayback?.artist;
  $: details = [$musoPlayback?.genre, $musoPlayback?.year].filter(Boolean).join(' · ');
  $: if (controlsOpen && (!$musoPlayback || (onlyWhenPlaying && !playing))) {
    const restoreFocus = document.activeElement === toggle || optionsPanel?.contains(document.activeElement);
    closeControls();
    if (restoreFocus) void tick().then(() => launchButton?.focus({ preventScroll: true }));
  }

  async function run(operation: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    error = '';
    try { await operation(); }
    catch (e) { error = String(e); }
    finally { busy = false; }
  }

  function closeControls() {
    controlsOpen = false;
    choosingDevice = false;
    revision++;
  }

  async function toggleControls() {
    if (choosingDevice) {
      await showDevices(false);
      return;
    }
    if (controlsOpen) {
      closeControls();
      toggle.focus({ preventScroll: true });
      return;
    }
    const current = ++revision;
    controlsOpen = true;
    audioError = '';
    rooms = [];
    level = committedLevel = null;
    loading = 'devices';
    await tick();
    if (current !== revision) return;
    deviceButton.focus({ preventScroll: true });
    await volumeWrite;
    if (current !== revision) return;
    const [available, gain] = await Promise.allSettled([outputs(), volume()]);
    if (current !== revision) return;
    if (available.status === 'fulfilled') rooms = available.value;
    if (gain.status === 'fulfilled') level = committedLevel = gain.value;
    const failure = available.status === 'rejected' ? available : gain.status === 'rejected' ? gain : null;
    if (failure) audioError = String(failure.reason);
    loading = null;
  }

  async function showDevices(open: boolean) {
    choosingDevice = open;
    await tick();
    if (!controlsOpen || choosingDevice !== open) return;
    if (open) focusDevice(picker.querySelector<HTMLButtonElement>('[aria-pressed="true"]'));
    else deviceButton.focus({ preventScroll: true });
  }

  function focusDevice(row?: HTMLButtonElement | null) {
    if (!row) return;
    row.focus({ preventScroll: true });
    const list = picker.getBoundingClientRect();
    const choice = row.getBoundingClientRect();
    if (choice.top < list.top) picker.scrollTop += choice.top - list.top;
    else if (choice.bottom > list.bottom) picker.scrollTop += choice.bottom - list.bottom;
  }

  function navigateDevices(event: KeyboardEvent) {
    const rows = Array.from(picker.querySelectorAll('button'));
    const index = rows.indexOf(document.activeElement as HTMLButtonElement);
    let next;
    switch (event.key) {
      case 'ArrowDown': next = Math.min(rows.length - 1, index + 1); break;
      case 'ArrowUp': next = Math.max(0, index - 1); break;
      case 'Home': next = 0; break;
      case 'End': next = rows.length - 1; break;
      default: return;
    }
    event.preventDefault();
    focusDevice(rows[next]);
  }

  async function changeOutput(id: number | null) {
    if (loading) return;
    if (id === outputId) {
      await showDevices(false);
      return;
    }
    const current = ++revision;
    audioError = '';
    loading = 'output';
    try {
      // Commit the last gesture to the old speaker before selecting the next one.
      await volumeWrite;
      const gain = await selectOutput(id);
      if (current === revision) {
        level = committedLevel = gain;
        if (choosingDevice) await showDevices(false);
      }
    } catch (e) {
      if (current === revision) {
        audioError = String(e);
        try {
          const gain = await volume();
          if (current === revision) level = committedLevel = gain;
        } catch {
          if (current === revision) level = committedLevel = null;
        }
      }
    } finally {
      if (current === revision) loading = null;
    }
  }

  function previewVolume(value: number) {
    level = Math.max(0, Math.min(100, value));
    volumeIntent++;
  }

  function changeVolume(value: number) {
    if (loading || level == null) return;
    previewVolume(value);
    queuedGain = level;
    audioError = '';
    volumeWrite ??= flushVolume();
  }

  async function flushVolume() {
    // At most one write is in flight. A burst of taps retains its final target.
    while (queuedGain != null) {
      const current = revision;
      const intent = volumeIntent;
      const target = queuedGain;
      queuedGain = null;
      try {
        const gain = await setVolume(target);
        if (current === revision) {
          committedLevel = gain;
          if (intent === volumeIntent) level = gain;
        }
      } catch (e) {
        if (current === revision && intent === volumeIntent) {
          try {
            const gain = await volume();
            if (current === revision) committedLevel = gain;
          } catch { /* The last confirmed gain remains available. */ }
          if (current === revision && intent === volumeIntent) {
            level = committedLevel;
            audioError = String(e);
          }
        }
      }
    }
    volumeWrite = null;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && controlsOpen) {
      event.stopPropagation();
      event.preventDefault();
      void toggleControls();
    }
  }
</script>

{#if !onlyWhenPlaying || playing}
<!-- Controls are also mounted inside the standby surface, where a background click exits standby. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions a11y_no_static_element_interactions -->
<section class="muso" class:connected={!!$musoPlayback} class:with-record={!!record && !controlsOpen} data-muso-widget aria-label="Muso Musiksteuerung" on:click|stopPropagation on:keydown={onKeydown}>
  <header>
    <button bind:this={albumButton} class="wordmark" type="button" aria-label="Albumauswahl öffnen" aria-haspopup="dialog" on:click={() => picking = true}>Muso</button>
    {#if !$musoPlayback}<span class="connection" role="status">{error || $connectionMessage}</span>{/if}
    {#if $musoPlayback?.outputName}<span class="room">{$musoPlayback.outputName}</span>{/if}
    <button bind:this={launchButton} class="expand" type="button" aria-label="Muso öffnen" title="Muso öffnen" disabled={busy}
      on:click={() => run(() => transport('open'))}>
      <ExpandIcon />
    </button>
  </header>

  {#if $musoPlayback}
  <div class="stage">
    <div class="panel artwork" inert={controlsOpen} aria-hidden={controlsOpen}>
      {#if record}
        <div class="cover" aria-hidden="true">
          {#if $coverArt}
            <img src={$coverArt} alt="" draggable="false" />
          {:else}
            <svg class="blank-cover" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="32" r="26"/><circle cx="32" cy="32" r="9"/><circle cx="32" cy="32" r="2"/><path d="M12 32a20 20 0 0 1 17-20m23 20a20 20 0 0 1-17 20"/></svg>
          {/if}
        </div>
        <div class="caption">
          {#if error}
            <p class="error hover-scroll" role="status">{error}</p>
          {:else}
            {#if artist}<p class="artist" title={artist}>{artist}</p>{/if}
            {#if $musoPlayback.album}<p class="album" title={$musoPlayback.album}>{$musoPlayback.album}</p>{/if}
            {#if details}<p class="metadata" title={details}>{details}</p>{/if}
            {#if $musoPlayback.title}<p class="track" title={$musoPlayback.title}>{$musoPlayback.title}</p>{/if}
          {/if}
        </div>
      {:else}
        <p class="empty hover-scroll" role="status">{error || 'Keine Platte ausgewählt'}</p>
      {/if}
    </div>
    <div class="panel options" bind:this={optionsPanel} tabindex="-1" role="region" aria-label="Audioausgabe und Lautstärke" inert={!controlsOpen} aria-hidden={!controlsOpen}>
      {#if choosingDevice}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <div class="device-list hover-scroll" role="group" aria-label="Lautsprecher auswählen" bind:this={picker} on:keydown={navigateDevices}>
          {#each devices as device (device.id)}
            <button type="button" class="device-choice" aria-pressed={device.id === outputId}
              aria-disabled={loading === 'output'} on:click={() => changeOutput(device.id)} title={device.name}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                {#if device.id === null}<path d="M3 5h18v12H3zm6 15h6m-3-3v3"/>
                {:else}<rect x="6" y="2.5" width="12" height="19" rx="2"/><circle cx="12" cy="14" r="3.1"/><circle cx="12" cy="7" r=".8"/>{/if}
              </svg>
              <span>{device.name}</span>
              {#if device.id === outputId}<svg class="check" viewBox="0 0 24 24" aria-hidden="true"><path d="m5 12 4 4L19 6"/></svg>{/if}
            </button>
          {/each}
        </div>
      {:else}
        <div class="fields">
          <button type="button" class="device" bind:this={deviceButton} aria-disabled={loading != null}
            aria-label={'Lautsprecher auswählen, aktuell ' + deviceName}
            on:click={() => { if (!loading) void showDevices(true); }}>
            <svg class="speaker-icon" viewBox="0 0 24 24" aria-hidden="true"><rect x="6" y="2.5" width="12" height="19" rx="2"/><circle cx="12" cy="14" r="3.1"/><circle cx="12" cy="7" r=".8"/></svg>
            <span class="device-caption"><span class="control-label">Lautsprecher</span><span class="device-name">{deviceName}</span></span>
            <svg class="chevron" viewBox="0 0 24 24" aria-hidden="true"><path d="m9 6 6 6-6 6"/></svg>
          </button>
          <div class="gain">
            <div class="gain-caption"><span class="control-label">Lautstärke</span><span class="readout">{level == null ? '–' : level + ' %'}</span></div>
            <div class="adjust">
              <button type="button" aria-label="Leiser" aria-disabled={loading != null || level == null || level === 0}
                on:click={() => { if (level != null && level > 0) changeVolume(level - 5); }}>
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 12h12"/></svg>
              </button>
              <input aria-label="Lautstärke" type="range" min="0" max="100" step="1" value={level ?? 0}
                aria-valuetext={level == null ? 'Nicht verfügbar' : level + ' Prozent'} disabled={loading != null || level == null}
                style:--fill={(level ?? 0) + '%'}
                on:input={(event) => previewVolume(event.currentTarget.valueAsNumber)}
                on:change={(event) => changeVolume(event.currentTarget.valueAsNumber)} />
              <button type="button" aria-label="Lauter" aria-disabled={loading != null || level == null || level === 100}
                on:click={() => { if (level != null && level < 100) changeVolume(level + 5); }}>
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 12h12m-6-6v12"/></svg>
              </button>
            </div>
          </div>
        </div>
      {/if}
    </div>
  </div>

  <footer>
      <div class="transport" inert={controlsOpen} aria-hidden={controlsOpen}>
        <button type="button" disabled={busy || !$musoPlayback.hasRecord} aria-label="Vorheriger Titel" title="Vorheriger Titel" on:click={() => run(() => transport('previous'))}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 5v14"/><path class="solid" d="M18 5 8 12l10 7z"/></svg>
        </button>
        <button type="button" disabled={busy || !$musoPlayback.canPlay} aria-label={playing ? 'Pausieren' : 'Abspielen'} title={playing ? 'Pausieren' : 'Abspielen'}
          on:click={() => run(() => transport(playing ? 'pause' : 'play'))}>
          <svg viewBox="0 0 24 24" aria-hidden="true">{#if playing}<path class="solid" d="M6 5h4v14H6zm8 0h4v14h-4z"/>{:else}<path class="solid" d="M7 4v16l13-8z"/>{/if}</svg>
        </button>
        <button type="button" disabled={busy || !$musoPlayback.hasRecord} aria-label="Nächster Titel" title="Nächster Titel" on:click={() => run(() => transport('next'))}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M18 5v14"/><path class="solid" d="m6 5 10 7-10 7z"/></svg>
        </button>
      </div>
      {#if controlsOpen}
        <p class="notice hover-scroll" class:error={!!audioError} role="status">{audioError || (loading === 'devices' ? 'Lade Audioausgabe …' : loading === 'output' ? 'Wechsle Lautsprecher …' : '')}</p>
      {/if}
      <button bind:this={toggle} class="output" type="button" aria-expanded={controlsOpen}
        aria-label={choosingDevice ? 'Zurück zur Lautstärke' : controlsOpen ? 'Zurück zur Wiedergabe' : 'Audioausgabe und Lautstärke'}
        title={choosingDevice ? 'Zurück zur Lautstärke' : controlsOpen ? 'Zurück zur Wiedergabe' : 'Audioausgabe und Lautstärke'} on:click={toggleControls}>
        {#if controlsOpen}
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m10 5-7 7 7 7M3 12h17"/></svg>
        {:else}
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 9h4l5-4v14l-5-4H3zm13-1a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14"/></svg>
        {/if}
      </button>
  </footer>
  {/if}
{#if picking}<MusoAlbumPicker getLauncher={() => albumButton} onClose={() => { picking = false; albumButton?.focus({ preventScroll: true }); }}/>{/if}
</section>
{/if}

<style>
  .muso {
    --ink: #e8e6e1; --dim: #aaa9a1;
    --accent: var(--dashbo-accent, #ff763f);
    --cover-width: clamp(72px, 42cqw, 184px); --card-pad: 6px; --record-gap: 12px;
    position: relative; container-type: inline-size; min-width: 0; overflow: hidden; color: var(--ink);
    background: radial-gradient(ellipse at 50% 30%, #282825 0%, #171716 48%, #111110 85%);
    border: 1px solid #ffffff1a; border-radius: 9px;
    font: 14px/1.3 var(--app-font); color-scheme: dark;
  }
  header, footer { display: flex; align-items: center; padding-inline: 12px; }
  header { gap: 8px; padding-left: 12px; padding-right: 6px; }
  .connected header { position: absolute; z-index: 1; inset: 2px 0 auto; pointer-events: none; }
  .connected header button { pointer-events: auto; }
  .with-record header { left: calc(var(--card-pad) + var(--cover-width) + var(--record-gap)); padding-left: 0; }
  header:has(.connection) { padding-block: 4px; }
  .connection { color: var(--dim); font-size: 12px; line-height: 1.35; overflow-wrap: anywhere; }
  .wordmark { font-size: 10px; text-transform: uppercase; letter-spacing: .15em; color: var(--ink); }
  .room { font-size: 10px; color: var(--dim); }
  .room, .album, .artist, .metadata, .track { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  button { display: grid; place-items: center; min-width: 38px; height: 36px; touch-action: manipulation; border-radius: 4px; background: transparent; color: #b7b6af; }
  button:hover, button:focus-visible { color: white; background: #ffffff10; }
  button:focus-visible, input:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  button:disabled { opacity: .35; }
  .expand, .output, .transport button { width: 44px; height: 44px; padding: 12px; border-radius: 9px; }
  .expand { flex: none; margin-left: auto; }
  svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
  .solid { fill: currentColor; stroke: none; }
  .stage { position: relative; height: clamp(200px,46cqw,210px); overflow: hidden; }
  .panel { position: absolute; inset: 0; min-width: 0; transition: transform 200ms ease, opacity 160ms ease; }
  .artwork { display: grid; grid-template-columns: var(--cover-width) minmax(0,1fr); align-items: stretch; gap: var(--record-gap); padding: var(--card-pad); }
  .artwork[inert] { transform: translateX(-8%); opacity: 0; }
  .cover { display: grid; place-items: center; min-height: 0; overflow: hidden; margin: calc(-1 * var(--card-pad)); margin-right: 0; background: linear-gradient(145deg, #393a34, #21221e); }
  .cover img { width: 100%; height: 100%; min-height: 0; object-fit: cover; transform: scale(1.035); }
  .cover .blank-cover { width: min(58%,72px); height: auto; color: #77796d; stroke-width: 1; }
  .caption { align-self: safe center; min-width: 0; padding-block: 36px 39px; padding-right: 3px; }
  .artist { color: #d3d2c9; font-size: 10px; text-transform: uppercase; letter-spacing: .08em; }
  .album { font-size: clamp(15px,4.1cqw,19px); line-height: 1.15; font-weight: 600; margin-top: 3px; }
  .metadata { color: var(--dim); font-size: 10px; margin-top: 4px; }
  .track { font-size: 12px; color: #e3e1da; margin-top: 5px; }
  .empty { grid-column: 1/-1; align-self: center; text-align: center; color: var(--dim); font-size: 12px; }
  .error { color: #ffb79b; font-size: 11px; overflow-wrap: anywhere; max-height: 70px; overflow: auto; }
  footer { position: absolute; inset: auto 0 3px; min-height: 44px; padding-inline: var(--card-pad); pointer-events: none; }
  .transport { display: flex; gap: 0; }
  .with-record .transport { margin-left: calc(var(--cover-width) + var(--record-gap) - 7px); }
  .transport:not([inert]), .output { pointer-events: auto; }
  .transport[inert] { visibility: hidden; }
  .output { position: absolute; right: 6px; bottom: 0; }
  .output[aria-expanded="true"] { color: var(--dashbo-accent-light, var(--accent)); }
  .options { display: grid; inset-block: 42px 44px; align-items: safe center; padding-inline: clamp(14px, 5cqw, 26px); overflow-y: auto; }
  .options:focus { outline: none; }
  .options:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .options[inert] { transform: translateX(8%); opacity: 0; }
  .fields, .device-list { width: 100%; max-width: 25rem; min-width: 0; margin-inline: auto; }
  .fields { display: grid; gap: 7px; }
  .device, .device-choice {
    width: 100%; min-width: 0; min-height: 44px; display: grid; grid-template-columns: 21px minmax(0, 1fr) 16px;
    align-items: center; justify-items: start; gap: 10px; padding: 3px 13px;
    border-radius: 6px; color: var(--ink); text-align: left;
  }
  .device { border: 1px solid #ffffff24; background: #ffffff08; }
  .speaker-icon, .device-choice > svg { justify-self: center; color: var(--dim); }
  .device-caption { min-width: 0; display: grid; }
  .control-label { font: 10px/1.3 var(--app-font); color: var(--dim); }
  .device-name, .device-choice > span { width: 100%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: 13px; }
  .chevron { width: 14px; justify-self: end; color: var(--dim); }
  .device-list { height: 100%; overflow: auto; overscroll-behavior: contain; }
  .device-choice { border-bottom: 1px solid #ffffff14; border-radius: 0; }
  .device-choice[aria-pressed="true"] { background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .device-choice .check, .readout { color: var(--dashbo-accent-light, var(--accent)); }
  .gain-caption { display: flex; align-items: center; justify-content: space-between; padding-inline: 2px; }
  .readout { font: 12px/1.3 var(--app-font); font-variant-numeric: tabular-nums; }
  .adjust { display: grid; grid-template-columns: 44px minmax(0, 1fr) 44px; align-items: center; gap: 5px; }
  .adjust button { width: 44px; height: 44px; position: relative; border-radius: 50%; }
  .adjust button::before { content: ''; position: absolute; inset: 6px; border: 1px solid #ffffff26; background: #ffffff08; border-radius: 50%; }
  .adjust svg { position: relative; pointer-events: none; }
  .adjust button:active::before { background: color-mix(in srgb, var(--accent) 22%, transparent); }
  .adjust button[aria-disabled="true"] { opacity: .4; }
  .adjust input {
    width: 100%; min-width: 0; height: 44px; margin: 0; padding: 0; appearance: none;
    background: transparent; cursor: pointer; touch-action: pan-y; border-radius: 5px; --rail: #484944;
  }
  .adjust input::-webkit-slider-runnable-track {
    height: 6px; border-radius: 4px; background: linear-gradient(to right, var(--accent) var(--fill), var(--rail) var(--fill));
  }
  .adjust input::-webkit-slider-thumb {
    appearance: none; width: 22px; height: 22px; margin-top: -8px; border-radius: 50%;
    border: 2px solid var(--accent); background: var(--dashbo-accent-light, #ffc8ab); box-shadow: 0 1px 5px #0009;
  }
  .adjust input::-moz-range-track { height: 6px; border-radius: 4px; background: var(--rail); }
  .adjust input::-moz-range-progress { height: 6px; border-radius: 4px; background: var(--accent); }
  .adjust input::-moz-range-thumb { width: 18px; height: 18px; border-radius: 50%; border: 2px solid var(--accent); background: var(--dashbo-accent-light, #ffc8ab); }
  .adjust input:disabled { opacity: .4; cursor: default; }
  .notice { position: absolute; inset: 1px 64px 4px 12px; margin: 0; align-content: safe center; overflow: auto; font-size: 11px; }
  @container (max-width: 336px) {
    .stage { height: 203px; }
    .caption { align-self: start; padding-block: 40px 0; }
    .album { margin-top: 1px; }
    .metadata { margin-top: 2px; }
    .track { margin-top: 3px; }
    .with-record .transport { transform: translateY(-46px); }
    .with-record .wordmark { letter-spacing: .08em; }
  }
  @container (max-width: 255px) {
    .options { padding-inline: 12px; }
    .fields { gap: 4px; }
    .adjust { gap: 1px; }
    .artwork { gap: 7px; grid-template-columns: minmax(54px,calc(100% - 126px)) minmax(0,1fr); }
    .with-record header { left: calc(100% - 125px); }
    .with-record .transport { margin-left: calc(100% - 136px); }
    .output { right: 6px; }
  }
  @media (prefers-reduced-motion: reduce) {
    .panel, .transport { transition: none; }
    .options[inert], .artwork[inert] { transform: none; }
  }
</style>
