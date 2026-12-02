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
  $: expanded = ['starting', 'listening', 'processing', 'acting'].includes(phase);
  $: moving = phase === 'listening' || phase === 'speaking';
  $: label = phase === 'listening' ? 'Aufnahme beenden'
    : phase === 'processing' ? 'Spracherkennung abbrechen'
    : phase === 'starting' ? 'Mikrofonstart abbrechen'
    : phase === 'acting' ? 'Sprachauftrag wird ausgeführt'
    : followup ? 'Antwort aufnehmen' : 'Sprachsteuerung starten';
  $: caption = phase === 'starting' ? 'Mikrofon startet …'
    : phase === 'processing' ? 'Sprache wird erkannt …'
    : phase === 'acting' ? 'Auftrag wird ausgeführt …' : automatic ? 'Ich höre zu …' : 'Aufnahme beenden';

  function capture(event: PointerEvent) {
    if (event.isPrimary && event.button === 0) (event.currentTarget as HTMLButtonElement).setPointerCapture(event.pointerId);
  }

  // The monthly calendar has its own stacking context on narrow layouts.
  // Keep the animated field above it and anchored to the agenda's actual position.
  function floatSurface(node: HTMLElement, floating: boolean) {
    const anchor = node.parentElement!;
    let lifted = false;
    function place() {
      const bounds = anchor.getBoundingClientRect();
      node.style.setProperty('--field-right', window.innerWidth - bounds.right + 'px');
      node.style.setProperty('--field-bottom', window.innerHeight - bounds.bottom + 'px');
    }
    function update(next: boolean) {
      if (lifted === next) return;
      lifted = next;
      if (next) {
        place();
        document.body.append(node);
        window.addEventListener('resize',place);
      } else {
        window.removeEventListener('resize',place);
        anchor.append(node);
      }
    }
    update(floating);
    return {update, destroy() {
      window.removeEventListener('resize',place);
      if (lifted) node.remove();
    }};
  }
</script>

<div class="voice-anchor" data-voice-field>
  <div class="surface" data-voice-field use:floatSurface={responding || phase !== 'ready'} class:floating={responding || phase !== 'ready'} class:expanded class:responding class:active={phase !== 'ready'} style:--answer-height={responseHeight + 'px'}>
    {#if responding}
      <div class="response-scroll" bind:clientHeight={responseHeight}><slot /></div>
    {:else}
      <button bind:this={mic} type="button" class="microphone" class:expanded data-voice-phase={phase}
        aria-label={label} aria-pressed={phase === 'listening'} title={phase === 'speaking' ? 'KI-Stimme von OpenAI · ' + label : label}
        disabled={phase === 'acting'} on:pointerdown={capture} on:click|stopPropagation={toggle}>
        {#if moving}
          <svg class="wave" aria-hidden="true" viewBox="0 0 128 32" preserveAspectRatio="none">
            <path d={waveLine} fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
          </svg>
        {:else if phase !== 'ready'}
          <span class="busy" aria-hidden="true"></span>
        {:else}
          <svg aria-hidden="true" width="23" height="23" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="2" width="6" height="13" rx="3"/><path d="M5 10v2a7 7 0 0 0 14 0v-2m-7 9v3m-3 0h6"/></svg>
        {/if}
        {#if expanded}<span class="caption" aria-hidden="true">
          {#if phase === 'listening' && automatic}
            <svg class="pause-ring" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor">
              <circle cx="8" cy="8" r="6" opacity=".3" />
              <circle cx="8" cy="8" r="6" pathLength="1" stroke-width="2" stroke-dasharray="1" stroke-dashoffset={1-pauseProgress} transform="rotate(-90 8 8)" />
              <rect x="6" y="6" width="4" height="4" rx=".7" fill="currentColor" stroke="none"/>
            </svg>
          {:else if phase === 'listening'}<b></b>{/if}{caption}
        </span>{/if}
      </button>
    {/if}
  </div>
</div>

<style>
  .voice-anchor { display: block; position: relative; width: 56px; height: 56px; }
  .surface {
    --record-width: min(180px,calc(100vw - 106px));
    --record-shift: max(0px, calc(50vw - 88px - var(--record-width) / 2));
    --answer-width: min(27rem,calc(100vw - 28px));
    position: absolute; right: 0; bottom: 0; isolation: isolate; box-sizing: border-box;
    width: 56px; height: 56px; padding: 0; overflow: hidden; border-radius: 28px;
    color: #fafafa; border: 1px solid rgb(245 245 245 / 27%);
    background-color: rgb(43 43 43 / 44%);
    background-image: url('../assets/dialog-grain.png'), linear-gradient(155deg,rgb(234 234 234 / 10%),rgb(35 35 35 / 14%) 66%,rgb(20 20 20 / 21%));
    background-size: 80px 80px, cover;
    backdrop-filter: blur(20px) saturate(38%);
    box-shadow: inset 0 1px 0 rgb(255 255 255 / 13%), 0 3px 12px rgb(12 12 12 / 20%);
    -webkit-tap-highlight-color: transparent;
    transition-property: transform, width, height, border-radius;
    transition-duration: 380ms; transition-timing-function: cubic-bezier(.22,.80,.24,1);
  }
  .surface:hover { border-color: rgb(255 255 255 / 49%); }
  .surface.floating { position: fixed; right: var(--field-right); bottom: var(--field-bottom); z-index: 210; pointer-events: auto; }
  .surface.active { background-color: rgb(37 37 37 / 53%); }
  .surface.expanded {
    width: var(--record-width); height: clamp(72px,12dvh,82px); border-radius: 41px;
    transform: translate(calc(-1 * var(--record-shift)), -6px);
  }
  .surface.responding {
    width: var(--answer-width); height: calc(var(--answer-height) + 2px); border-radius: 21px;
    transform: translate(calc(88px + var(--answer-width) / 2 - 50vw),-6px);
    background-color: rgb(32 34 36 / 92%); border-color: #ffffff47;
  }
  .response-scroll { box-sizing: border-box; width: calc(var(--answer-width) - 2px); max-height: min(65dvh,30rem); overflow-y: auto; overscroll-behavior: contain; scrollbar-width: thin; }
  .microphone { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 5px; width: 100%; height: 100%; padding: 0; border: 0; border-radius: inherit; background: transparent; color: inherit; user-select: none; touch-action: manipulation; }
  .microphone:focus-visible { outline: 2px solid white; outline-offset: -3px; }
  .wave { display: block; width: 34px; height: 23px; pointer-events: none; overflow: visible; filter: drop-shadow(0 1px 2px rgb(0 0 0 / 30%)); }
  .wave path { stroke-width: 1.65px; }
  .expanded .wave { width: 76%; height: 33px; }
  .expanded .wave path { stroke-width: 2.1px; }
  .caption { display: inline-flex; align-items: center; gap: .38rem; color: white; white-space: nowrap; font-size: 12px; font-weight: 600; letter-spacing: .01em; text-shadow: 0 1px 3px #0008; pointer-events: none; }
  .caption b { width: 9px; height: 9px; border-radius: 2px; background: currentColor; }
  .busy { width: 22px; height: 22px; border-radius: 50%; border: 2px solid #ffffff50; border-top-color: white; animation: voice-busy .85s linear infinite; }
  @keyframes voice-busy { to { transform: rotate(360deg); } }
  @media (max-width: 720px) { .surface.responding { transform: translate(calc(88px + var(--answer-width) / 2 - 50vw),-64px); } }
  @media (prefers-reduced-motion: reduce) { .surface { transition: none; } .busy { animation: none; } }
</style>
