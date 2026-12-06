<script lang="ts">
  import { onMount } from 'svelte';
  import Music2 from '@lucide/svelte/icons/music-2';
  import Play from '@lucide/svelte/icons/play';
  import Pause from '@lucide/svelte/icons/pause';
  import SkipForward from '@lucide/svelte/icons/skip-forward';
  import Volume2 from '@lucide/svelte/icons/volume-2';
  import MusoSound from './MusoSound.svelte';
  import { coverArt, musoPlayback, readMusoLaunchTarget, transport, type MusoLaunchTarget } from '$lib/stores/muso';
  import { pushToast } from '$lib/stores/toast';
  import MusoAlbumPicker from './MusoAlbumPicker.svelte';

  let picking = false;
  let soundOpen = false;
  let soundButton: HTMLButtonElement;
  let launcher: HTMLButtonElement;
  let details: HTMLDivElement;
  let busy = false;
  let launchTarget: MusoLaunchTarget = 'widget';
  onMount(() => { launchTarget = readMusoLaunchTarget(); });
  $: opensWidget = launchTarget === 'widget';
  $: launchLabel = opensWidget ? 'Albumauswahl öffnen' : 'Muso-App öffnen';
  $: expanded = $musoPlayback?.playback === 'playing' || $musoPlayback?.playback === 'paused';

  // Keep the last track visible while the player folds back into the note.
  let title = '', artist = '', artwork: string | null = null, playing = false;
  $: if (expanded && $musoPlayback) {
    title = $musoPlayback.title || $musoPlayback.album || 'Muso';
    artist = $musoPlayback.artist || $musoPlayback.albumArtist || '';
    artwork = $coverArt;
    playing = $musoPlayback.playback === 'playing';
  }
  $: if (!expanded && details?.contains(document.activeElement)) launcher.focus({preventScroll:true});

  function launch() {
    if (opensWidget) picking = true;
    else void run('open');
  }

  async function run(action: Parameters<typeof transport>[0]) {
    if (busy) return;
    busy = true;
    try { await transport(action); }
    catch (error) { pushToast(error instanceof Error ? error.message : 'Muso konnte die Aktion nicht ausführen.','error'); }
    finally { busy = false; }
  }
</script>

<div class="player" class:expanded data-muso-widget role="group" aria-label="Musikwiedergabe">
  <button class="launcher" type="button" bind:this={launcher} aria-haspopup={opensWidget ? 'dialog' : undefined}
    aria-label={launchLabel} title={launchLabel} disabled={busy} on:click={launch}>
    <span class="note"><Music2 size={18}/></span>
    <span class="cover">
      <Music2 size={17}/>
      {#if artwork}<img src={artwork} alt=""/>{/if}
    </span>
  </button>
  <div class="details" bind:this={details} inert={!expanded} aria-hidden={!expanded}>
    <span class="skin dashbo-dialog-glass" aria-hidden="true"></span>
    <button class="metadata" type="button" tabindex="-1" title={launchLabel} disabled={busy} on:click={launch}>
      <strong>{title}</strong><small>{artist}</small>
    </button>
    <button type="button" aria-label={playing ? 'Pausieren' : 'Abspielen'} disabled={busy || !$musoPlayback?.canPlay}
      on:click={() => run(playing ? 'pause' : 'play')}>{#if playing}<Pause size={17}/>{:else}<Play size={17}/>{/if}</button>
    <button type="button" aria-label="Nächster Titel" title="Nächster Titel" disabled={busy || !$musoPlayback?.hasRecord}
      on:click={() => run('next')}><SkipForward size={17}/></button>
    <button type="button" bind:this={soundButton} aria-label="Audioausgabe und Lautstärke" title="Audioausgabe und Lautstärke"
      aria-haspopup="dialog" aria-expanded={soundOpen} on:click={() => soundOpen = true}><Volume2 size={17}/></button>
  </div>
</div>
{#if soundOpen}<MusoSound anchor={soundButton} onClose={() => {
  soundOpen = false;
  (expanded ? soundButton : launcher)?.focus({preventScroll:true});
}}/>{/if}
{#if picking}<MusoAlbumPicker getLauncher={() => launcher} onClose={() => { picking = false; launcher?.focus({preventScroll:true}); }}/>{/if}

<style>
  .player {
    --slot:40px;
    --ease:cubic-bezier(.22,.8,.24,1);
    position:relative; isolation:isolate; display:flex; align-items:center; overflow:hidden;
    width:var(--slot); min-width:var(--slot); height:var(--slot); border-radius:10px;
    transition:width 320ms var(--ease);
  }
  .player.expanded {width:clamp(220px,23vw,280px);}
  button {display:grid;place-items:center;flex:none;width:var(--slot);height:var(--slot);border-radius:8px;color:#e8e6e1;}
  button:focus-visible {outline:2px solid currentColor;outline-offset:-3px;}
  button:disabled {opacity:.5;}
  .launcher {position:relative;z-index:1;border-radius:50%;color:var(--week-muted);}
  .launcher:hover {color:var(--week-ink);background:color-mix(in srgb,currentColor 10%,transparent);}
  .note,.cover {grid-area:1/1;display:grid;place-items:center;transition:opacity 180ms ease,transform 260ms var(--ease);}
  .cover {position:relative;width:32px;height:32px;border-radius:5px;overflow:hidden;background:#363a3d;color:#eef0ef;opacity:0;transform:scale(.78);}
  .cover img {position:absolute;inset:0;width:100%;height:100%;object-fit:cover;animation:reveal-cover 160ms ease-out;}
  @keyframes reveal-cover {from {opacity:0;} to {opacity:1;}}
  .expanded .cover {opacity:1;transform:none;}
  .expanded .note {opacity:0;transform:scale(.78);}
  .details {
    position:relative;display:flex;align-items:center;flex:1;min-width:0;height:100%;
    opacity:0;transition:opacity 180ms ease;
  }
  .expanded .details {opacity:1;}
  .skin {
    position:absolute;z-index:-1;inset:0 0 0 calc(-1 * var(--slot));pointer-events:none;border-radius:10px;
    --glass-tint:rgb(20 23 25 / 51%);--glass-blur:14px;
    --glass-shadow:inset 0 1px 1px rgb(255 255 255 / 13%);
    border:1px solid var(--glass-edge);
  }
  .metadata {display:flex;flex:1;min-width:0;flex-direction:column;justify-content:center;align-items:stretch;text-align:left;padding-inline:5px;}
  .metadata :is(strong,small) {white-space:nowrap;overflow:hidden;text-overflow:ellipsis;line-height:1.3;}
  strong {font-size:13px;font-weight:550;} small {font-size:12px;color:#c8cdcf;}
  .details button:hover {background:rgb(255 255 255 / 10%);}
  @media(max-width:600px){
    .player,.player.expanded {--slot:44px;width:var(--slot);position:static;isolation:auto;overflow:visible;}
    .details {
      position:absolute;inset:auto 0 calc(100% + 6px);height:44px;isolation:isolate;
      transform:translateY(6px);transition:opacity 180ms ease,transform 260ms var(--ease);
    }
    .expanded .details {transform:none;}
    .skin {left:0;}
    .metadata {padding-inline:12px;}
  }
  @media(prefers-reduced-motion:reduce){
    .player,.note,.cover,.details {transition:none;}
    .cover img {animation:none;}
  }
</style>
