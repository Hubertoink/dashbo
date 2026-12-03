<script lang="ts" context="module">
  export type VoicePrompt = {
    kind: 'confirm' | 'choose' | 'clarify';
    message: string;
    choices?: { id: string; label: string }[];
  };
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import type { MusicSuggestion } from '$lib/stores/muso';
  import type { ToastVariant } from '$lib/stores/toast';
  import type { VoicePhase } from './MicrophoneButton.svelte';
  export let prompt: VoicePrompt | null = null;
  export let choiceLabel = 'Auswahl zum Termin';
  export let text: string;
  export let variant: ToastVariant;
  export let audioFailed: boolean;
  export let binary: boolean;
  export let albums: MusicSuggestion[] = [];
  export let phase: VoicePhase;
  export let replyHint: string;
  export let waveLine: string;
  export let chooseAlbum: (album: MusicSuggestion) => void;
  export let chooseCalendar: (id: string) => void;
  export let answer: (choice: 'Ja' | 'Nein') => void;
  export let record: () => void;
  export let close: () => void;
  let heading: HTMLParagraphElement;
  $: question = prompt?.message || text;
  $: confirm = prompt?.kind === 'confirm' || binary;
  $: focusQuestion(question);

  async function focusQuestion(question: string) {
    if (!question || typeof document === 'undefined') return;
    const active = document.activeElement;
    if (active && active !== document.body && !active.closest('[data-voice-field]')) return;
    await tick();
    if (heading?.isConnected) heading.focus({preventScroll: true});
  }
</script>

<div class="response" data-voice-response={prompt?.kind ?? (binary ? 'confirm' : albums.length ? 'choose' : 'clarify')}>
  <p bind:this={heading} tabindex="-1" role="status" aria-live="polite" aria-atomic="true" data-voice-toast={variant}>{question}</p>
  {#if text && text !== question && variant === 'error'}<small role="status">{text}</small>{/if}
  {#if audioFailed}<small>Sprachausgabe nicht verfügbar.</small>{/if}
  {#if replyHint}<small role="status">{replyHint}</small>{/if}
  <div class="actions">
    {#if confirm}
      <div class="decisions" role="group" aria-label="Bestätigung">
        <button type="button" class="yes dashbo-primary" on:click={() => prompt?.kind === 'confirm' ? chooseCalendar('yes') : answer('Ja')}>
          <svg aria-hidden="true" viewBox="0 0 24 24"><path d="m5 12 4 4L19 6"/></svg>Ja
        </button>
        <button type="button" on:click={() => prompt?.kind === 'confirm' ? chooseCalendar('no') : answer('Nein')}>
          <svg aria-hidden="true" viewBox="0 0 24 24"><path d="m7 7 10 10M17 7 7 17"/></svg>Nein
        </button>
      </div>
    {:else if prompt?.kind === 'choose'}
      <div class="choices" role="group" aria-label={choiceLabel}>
        {#each prompt.choices ?? [] as choice (choice.id)}
          <button type="button" class="choice" on:click={() => chooseCalendar(choice.id)}>{choice.label}
            <svg aria-hidden="true" viewBox="0 0 24 24"><path d="m9 6 6 6-6 6"/></svg>
          </button>
        {/each}
      </div>
    {:else if albums.length}
      <div class="choices" role="group" aria-label="Musikalbum auswählen">
        {#each albums as item}
          <button type="button" class="choice album-choice" aria-label={item.album + ' von ' + item.artist + ' abspielen'} on:click={() => chooseAlbum(item)}>
            <span>{item.album} · {item.artist}</span>
            <svg aria-hidden="true" viewBox="0 0 24 24"><path d="m8 5 10 7-10 7z"/></svg>
          </button>
        {/each}
      </div>
    {/if}
    <div class="reply-controls">
      <button type="button" class="record" data-voice-phase={phase} on:click={record}>
        {#if phase === 'speaking' || phase === 'listening'}
          <svg class="wave" aria-hidden="true" viewBox="0 0 128 32" preserveAspectRatio="none"><path d={waveLine} vector-effect="non-scaling-stroke"/></svg>
        {:else}
          <svg aria-hidden="true" viewBox="0 0 24 24"><rect x="9" y="3" width="6" height="12" rx="3"/><path d="M5 10v2a7 7 0 0 0 14 0v-2m-7 9v3"/></svg>
        {/if}
        {phase === 'listening' ? 'Antwort senden' : phase === 'starting' ? 'Mikrofonstart abbrechen' : 'Antwort sprechen'}
      </button>
      <button type="button" class="close" on:click={close} aria-label="Schließen" title="Schließen">
        <svg aria-hidden="true" viewBox="0 0 24 24"><path d="m6 6 12 12M18 6 6 18"/></svg>
      </button>
    </div>
  </div>
</div>

<style>
  .response { padding: 20px 20px 12px; text-align: left; color: #fafafa; font-size: .9375rem; line-height: 1.45; overflow-wrap: anywhere; }
  p { margin: 0; font-size: 1.0625rem; font-weight: 300; animation: question-up 300ms cubic-bezier(.22,.80,.24,1) both; }
  p:focus { outline: none; }
  small { display: block; margin-top: 6px; color: #ffffffa0; font-size: .8125rem; }
  .actions { display: grid; gap: 6px; margin-top: 16px; animation: actions-in 200ms 80ms ease-out both; }
  .decisions { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 8px; }
  .choices { display: grid; gap: 6px; }
  button { display: inline-flex; align-items: center; justify-content: center; gap: 7px; min-height: 44px; padding: 8px 14px; border: 1px solid #ffffff26; border-radius: 999px; background: transparent; color: inherit; font: inherit; font-weight: 400; touch-action: manipulation; }
  button.yes { color: #0a0a0a; background: #fff; border-color: #fff; }
  .decisions button { font-weight: 500; }
  .choice { justify-content: space-between; text-align: left; border-radius: 14px; }
  button:focus-visible { outline: 2px solid white; outline-offset: -3px; }
  button:active { box-shadow: inset 0 0 0 2px #ffffff90; }
  @media (hover: hover) { button:hover { border-color: #ffffff99; } }
  svg { flex: 0 0 auto; width: 18px; height: 18px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .reply-controls { display: flex; justify-content: space-between; gap: 7px; }
  .record,.close { background: transparent; border-color: transparent; font-size: .875rem; }
  .record { padding-inline: 5px 10px; }
  .close { width: 44px; padding: 0; }
  .wave { width: 22px; }
  @keyframes question-up { from { opacity: 0; transform: translateY(10px); } to { opacity: 1; transform: none; } }
  @keyframes actions-in { from { opacity: 0; transform: translateY(5px); } to { opacity: 1; transform: none; } }
  @media (prefers-reduced-motion: reduce) { p, .actions { animation: none; } }
</style>
