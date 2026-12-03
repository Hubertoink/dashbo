<script lang="ts" context="module">
  export type VoicePhase = 'ready' | 'starting' | 'listening' | 'processing' | 'acting' | 'speaking';
</script>
<script lang="ts">
  import { tick } from 'svelte';
  export let toggle: () => void;
  export let phase: VoicePhase = 'ready';
  export let waveLine: string;
  export let followup = false;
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
  $: expanded = phase === 'listening' || busy;
  $: moving = phase === 'listening' || phase === 'speaking';
  $: label = phase === 'listening' ? 'Aufnahme beenden'
    : phase === 'processing' ? 'Spracherkennung abbrechen'
    : phase === 'starting' ? 'Mikrofonstart abbrechen'
    : phase === 'acting' ? 'Sprachauftrag wird ausgeführt'
    : followup ? 'Antwort aufnehmen' : 'Sprachsteuerung starten';

  function capture(event: PointerEvent) {
    if (event.isPrimary && event.button === 0) (event.currentTarget as HTMLButtonElement).setPointerCapture(event.pointerId);
  }

</script>

<div class="voice-anchor" data-voice-field>
  <div class="surface" class:voice-gradient={phase !== 'ready' || responding} data-voice-field class:expanded class:listening={phase === 'listening'} class:responding style:--answer-height={responseHeight + 'px'}>
    {#if responding}
      <div class="response-scroll" bind:clientHeight={responseHeight}><slot /></div>
    {:else}
      <button bind:this={mic} type="button" class="microphone" class:expanded data-voice-phase={phase}
        aria-label={label} aria-pressed={phase === 'listening'} title={phase === 'speaking' ? 'KI-Stimme von OpenAI · ' + label : label}
        disabled={phase === 'acting'} on:pointerdown={capture} on:click|stopPropagation={toggle}>
        {#if phase === 'listening' && automatic}
          <svg class="pause-ring" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" aria-hidden="true">
            <circle cx="8" cy="8" r="6" opacity=".3" />
            <circle cx="8" cy="8" r="6" pathLength="1" stroke-width="2" stroke-dasharray="1" stroke-dashoffset={1-pauseProgress} transform="rotate(-90 8 8)" />
            <rect x="6" y="6" width="4" height="4" rx=".7" fill="currentColor" stroke="none"/>
          </svg>
        {:else if phase === 'listening'}<span class="stop" aria-hidden="true"></span>{/if}
        {#if moving}
          <svg class="wave" aria-hidden="true" viewBox="0 0 128 32" preserveAspectRatio="none">
            <path d={waveLine} fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
          </svg>
        {:else if busy}
          <span class="busy" aria-hidden="true"></span>
        {:else}
          <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="2" width="6" height="13" rx="3"/><path d="M5 10v2a7 7 0 0 0 14 0v-2m-7 9v3m-3 0h6"/></svg>
        {/if}
        {#if busy}<span class="caption" aria-hidden="true">{phase === 'processing' ? 'Sprache wird erkannt …' : 'Auftrag wird ausgeführt …'}</span>{/if}
      </button>
    {/if}
  </div>
</div>

<style>
  .voice-anchor { display: block; position: relative; width: 44px; height: 44px; }
  .surface {
    --record-width: min(180px,calc(100vw - 106px));
    --answer-width: min(27rem,calc(100vw - 28px));
    position: absolute; left: 50%; bottom: 0; transform:translateX(-50%); isolation: isolate; box-sizing: border-box;
    width: 44px; height: 44px; padding: 0; overflow: hidden; border-radius: 28px;
    color: #fafafa; border: 1px solid rgb(245 245 245 / 27%);
    box-shadow: inset 0 1px 0 rgb(255 255 255 / 13%), 0 3px 12px rgb(12 12 12 / 20%);
    -webkit-tap-highlight-color: transparent;
    transition-property: transform, width, height, border-radius;
    transition-duration: 380ms; transition-timing-function: cubic-bezier(.22,.80,.24,1);
  }
  .surface:not(.voice-gradient) { color:#ffffffb8; background:rgb(18 19 21 / 30%); border-color:transparent; box-shadow:none; }
  .surface:not(.voice-gradient):hover { color:white; background:rgb(18 19 21 / 55%); }
  .surface.voice-gradient { animation: voice-appear .24s ease-out; }
  @keyframes voice-appear { from { opacity:.65; } to { opacity:1; } }
  .surface.expanded {
    width: var(--record-width); height: clamp(72px,12dvh,82px); border-radius: 41px;
  }
  .surface.listening { height:48px; }
  .listening .microphone { flex-direction:row; gap:10px; padding-inline:16px; }
  .listening .wave { flex:1; min-width:0; }
  .pause-ring { flex:none; }
  .surface.responding {
    width: var(--answer-width); height: calc(var(--answer-height) + 2px); border-radius: 21px;
    border-color: #ffffff47;
  }
  .response-scroll { box-sizing: border-box; width: calc(var(--answer-width) - 2px); max-height: min(65dvh,30rem); overflow-y: auto; overscroll-behavior: contain; scrollbar-width: thin; }
  .microphone { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 5px; width: 100%; height: 100%; padding: 0; border: 0; border-radius: inherit; background: transparent; color: inherit; user-select: none; touch-action: manipulation; }
  .microphone:focus-visible { outline: 2px solid white; outline-offset: -3px; }
  .wave { display: block; width: 34px; height: 23px; pointer-events: none; overflow: visible; filter: drop-shadow(0 1px 2px rgb(0 0 0 / 30%)); }
  .wave path { stroke-width: 1.65px; }
  .expanded .wave { width: 76%; height: 33px; }
  .expanded .wave path { stroke-width: 2.1px; }
  .caption { display: inline-flex; align-items: center; gap: .38rem; color: white; white-space: nowrap; font-size: 12px; font-weight: 600; letter-spacing: .01em; text-shadow: 0 1px 3px #0008; pointer-events: none; }
  .stop { flex:none; width:9px; height:9px; border-radius:2px; background:currentColor; }
  .busy { width: 22px; height: 22px; border-radius: 50%; border: 2px solid #ffffff50; border-top-color: white; animation: voice-busy .85s linear infinite; }
  @keyframes voice-busy { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .surface { transition: none; } .busy,.surface.voice-gradient { animation: none; } }
</style>
