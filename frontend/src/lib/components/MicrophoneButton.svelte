<script lang="ts" context="module">
  export type VoicePhase = 'ready' | 'starting' | 'listening' | 'processing' | 'acting' | 'speaking';
</script>
<script lang="ts">
  import { tick } from 'svelte';
  import TubeBackground from './TubeBackground.svelte';
  export let toggle: () => void;
  export let phase: VoicePhase = 'ready';
  export let waveLine: string;
  export let followup = false;
  export let live = false;
  export let automatic = false;
  export let pauseProgress = 0;
  export let responding = false;
  let responseHeight = 120;
  let mic: HTMLButtonElement;
  let restoreFocus = false;
  let lastResponse = false;
  $: restoreAfterAnswer(responding, phase);
  async function restoreAfterAnswer(show: boolean, current: VoicePhase) {
    if (typeof document === 'undefined') return;
    if (lastResponse && !show) restoreFocus = Boolean(document.activeElement?.closest('[data-voice-response]'));
    lastResponse = show;
    if (!restoreFocus || show || current === 'acting') return;
    await tick();
    if (document.activeElement === document.body && mic?.isConnected && !mic.disabled) mic.focus({preventScroll:true});
    restoreFocus = false;
  }
  $: busy = phase === 'processing' || phase === 'acting';
  // Jump rhythm of the tube surface tells the state apart together with the shape.
  $: tubePace = responding ? .08 : ({ ready: 0, starting: .6, listening: .3, processing: .92, acting: .85, speaking: .5 } as const)[phase];
  $: tubeStrength = phase === 'processing' || phase === 'acting' ? 1.3 : 1;
  $: expanded = phase === 'listening' || busy;
  $: moving = phase === 'listening' || phase === 'speaking';
  $: label = live ? 'Live-Gespräch beenden' : phase === 'listening' ? 'Aufnahme beenden'
    : phase === 'processing' ? 'Spracherkennung abbrechen'
    : phase === 'starting' ? 'Mikrofonstart abbrechen'
    : phase === 'acting' ? 'Sprachauftrag wird ausgeführt'
    : followup ? 'Antwort aufnehmen' : 'Sprachsteuerung starten';

  function capture(event: PointerEvent) {
    if (event.isPrimary && event.button === 0) (event.currentTarget as HTMLButtonElement).setPointerCapture(event.pointerId);
  }

</script>

<div class="voice-anchor" data-voice-field>
  <div class="surface" class:active={phase !== 'ready' || responding} data-voice-field data-shape={responding ? 'answer' : phase}
    class:expanded class:listening={phase === 'listening'} class:responding style:--answer-height={responseHeight + 'px'}>
    {#if phase !== 'ready' || responding}<TubeBackground pace={tubePace} strength={tubeStrength} dim={responding ? .5 : .3} />{/if}
    {#if responding}
      <div class="response-scroll" bind:clientHeight={responseHeight}><slot /></div>
    {:else}
      <button bind:this={mic} type="button" class="microphone" class:expanded data-voice-phase={phase}
        aria-label={label} aria-pressed={phase === 'listening'} title={phase === 'speaking' ? 'KI-Stimme von OpenAI · ' + label : label}
        disabled={!live && phase === 'acting'} on:pointerdown={capture} on:click|stopPropagation={toggle}>
        {#if phase === 'listening' && automatic}
          <svg class="pause-ring" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" aria-hidden="true">
            <circle cx="8" cy="8" r="6" opacity=".25" />
            <circle cx="8" cy="8" r="6" pathLength="1" stroke-width="2" stroke-dasharray="1" stroke-dashoffset={1-pauseProgress} transform="rotate(-90 8 8)" />
          </svg>
        {/if}
        {#if live}<span class="live-label">Live ×</span>{/if}
        {#if moving}
          <svg class="wave" aria-hidden="true" viewBox="0 0 128 32" preserveAspectRatio="none">
            <path d={waveLine} fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
          </svg>
        {:else if phase === 'ready'}
          <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="2" width="6" height="13" rx="3"/><path d="M5 10v2a7 7 0 0 0 14 0v-2m-7 9v3m-3 0h6"/></svg>
        {/if}
      </button>
    {/if}
  </div>
</div>

<style>
  .voice-anchor { display: block; position: relative; width: 44px; height: 44px; }
  .surface {
    --record-width: min(180px,calc(100vw - 106px));
    --answer-width: min(27rem,calc(100vw - 28px));
    --ease: cubic-bezier(.22,.80,.24,1);
    position: absolute; left: 50%; bottom: 0; transform: translateX(-50%); isolation: isolate; box-sizing: border-box;
    width: 44px; height: 44px; padding: 0; overflow: hidden; border-radius: 28px; border: 0;
    color: #fafafa; -webkit-tap-highlight-color: transparent;
    transition: width 420ms var(--ease), height 420ms var(--ease), border-radius 420ms var(--ease), background-color .3s;
  }
  /* Idle: quiet translucent circle with the microphone glyph */
  .surface:not(.active) { color: #ffffffb8; background: rgb(18 19 21 / 30%); }
  .surface:not(.active):hover { color: white; background: rgb(18 19 21 / 55%); }

  /* Active states: CRT picture surface (TubeBackground) – no text, only shape and jump rhythm */
  .surface.active { background: #151515; box-shadow: 0 8px 26px rgb(0 0 0 / 30%); }

  /* starting: small circle that breathes */
  [data-shape="starting"] { animation: breathe 1.1s ease-in-out infinite; }

  /* listening / speaking: wide flat pill */
  [data-shape="listening"], [data-shape="speaking"] { width: var(--record-width); height: 48px; border-radius: 24px; }

  /* processing: collapses into a morphing drop */
  [data-shape="processing"] { width: 56px; height: 56px; animation: morph 2.4s ease-in-out infinite; }

  /* acting: narrow pill */
  [data-shape="acting"] { width: 112px; height: 34px; border-radius: 17px; }

  /* answer panel: same CRT surface, wide enough for the prompt */
  .surface.responding { width: var(--answer-width); height: calc(var(--answer-height) + 2px); border-radius: 22px; box-shadow: 0 12px 40px rgb(0 0 0 / 40%); }

  .response-scroll { box-sizing: border-box; width: calc(var(--answer-width) - 2px); max-height: min(65dvh,30rem); overflow-y: auto; overscroll-behavior: contain; scrollbar-width: thin; }
  .microphone { display: flex; align-items: center; justify-content: center; gap: 10px; width: 100%; height: 100%; padding: 0; border: 0; border-radius: inherit; background: transparent; color: inherit; user-select: none; touch-action: manipulation; }
  .listening .microphone { padding-inline: 16px; }
  .microphone:focus-visible { outline: 1px solid white; outline-offset: -3px; }
  .live-label { white-space:nowrap; font-size:12px; font-weight:600; }
  .wave { display: block; flex: 1; min-width: 0; width: 76%; height: 26px; pointer-events: none; overflow: visible; }
  .wave path { stroke-width: 1.6px; }
  .pause-ring { flex: none; opacity: .85; }

  @keyframes breathe { 0%, 100% { transform: translateX(-50%) scale(.88); } 50% { transform: translateX(-50%) scale(1); } }
  @keyframes morph {
    0%, 100% { border-radius: 50% 50% 50% 50% / 50% 50% 50% 50%; transform: translateX(-50%) scale(1); }
    25% { border-radius: 58% 42% 46% 54% / 46% 58% 42% 54%; transform: translateX(-50%) scale(1.05, .95); }
    50% { border-radius: 44% 56% 58% 42% / 56% 44% 56% 44%; transform: translateX(-50%) scale(.95, 1.05); }
    75% { border-radius: 52% 48% 40% 60% / 42% 52% 48% 58%; transform: translateX(-50%) scale(1.03); }
  }
  @media (prefers-reduced-motion: reduce) {
    .surface { transition: none; }
    .surface { animation: none !important; }
  }
</style>