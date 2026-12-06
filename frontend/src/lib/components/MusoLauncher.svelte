<script lang="ts">
  import { onMount } from 'svelte';
  import Music2 from '@lucide/svelte/icons/music-2';
  import Play from '@lucide/svelte/icons/play';
  import Pause from '@lucide/svelte/icons/pause';
  import SkipForward from '@lucide/svelte/icons/skip-forward';
  import { coverArt, musoPlayback, readMusoLaunchTarget, transport, type MusoLaunchTarget } from '$lib/stores/muso';
  import { pushToast } from '$lib/stores/toast';
  import MusoAlbumPicker from './MusoAlbumPicker.svelte';
  let picking = false;
  let launcher: HTMLButtonElement;
  let busy = false;
  let launchTarget: MusoLaunchTarget = 'widget';
  onMount(() => { launchTarget = readMusoLaunchTarget(); });
  $: opensWidget = launchTarget === 'widget';
  $: launchLabel = opensWidget ? 'Albumauswahl öffnen' : 'Muso-App öffnen';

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
{#if $musoPlayback && ($musoPlayback.playback === 'playing' || $musoPlayback.playback === 'paused')}
  {@const playing = $musoPlayback.playback === 'playing'}
  <div class="now-playing dashbo-dialog-glass" data-muso-widget role="group" aria-label="Musikwiedergabe">
    <button class="track" type="button" bind:this={launcher} aria-haspopup={opensWidget ? 'dialog' : undefined} aria-label={launchLabel} title={launchLabel} disabled={busy} on:click={launch}>
      <span class="cover">{#if $coverArt}<img src={$coverArt} alt=""/>{:else}<Music2 size={17}/>{/if}</span>
      <span class="metadata"><strong>{$musoPlayback.title || $musoPlayback.album || 'Muso'}</strong>
        <small>{$musoPlayback.artist || $musoPlayback.albumArtist || ''}</small></span>
    </button>
    <button type="button" aria-label={playing ? 'Pausieren' : 'Abspielen'} disabled={busy || !$musoPlayback.canPlay}
      on:click={() => run(playing ? 'pause' : 'play')}>{#if playing}<Pause size={17}/>{:else}<Play size={17}/>{/if}</button>
    <button type="button" aria-label="Nächster Titel" title="Nächster Titel" disabled={busy || !$musoPlayback.hasRecord}
      on:click={() => run('next')}><SkipForward size={17}/></button>
  </div>
{:else}
  <button class="idle" type="button" bind:this={launcher} aria-haspopup={opensWidget ? 'dialog' : undefined} aria-label={launchLabel} title={launchLabel} disabled={busy} on:click={launch}><Music2 size={18}/></button>
{/if}
{#if picking}<MusoAlbumPicker getLauncher={() => launcher} onClose={() => { picking = false; launcher?.focus(); }}/>{/if}
<style>
  .now-playing {
    --glass-tint: rgb(20 23 25 / 51%);
    --glass-blur: 14px;
    --glass-shadow: inset 0 1px 0 rgb(255 255 255 / 13%), 0 3px 12px rgb(0 0 0 / 18%);
    border: 1px solid var(--glass-edge);
  }
  .now-playing {display:flex;align-items:center;gap:2px;max-width:100%;padding:2px 3px;border-radius:10px;}
  button {display:grid;place-items:center;width:40px;height:40px;border-radius:50%;color:#e8e6e1;flex:none;}
  .idle {color:var(--week-muted);background:transparent;border:0;}
  .idle:hover {color:var(--week-ink);background:color-mix(in srgb,currentColor 10%,transparent);}
  .now-playing button:hover {background:rgb(255 255 255 / 10%);}
  button:focus-visible {outline:2px solid currentColor;outline-offset:-3px;}
  button:disabled {opacity:.5;}
  .track {display:flex;min-height:40px;height:auto;gap:9px;padding:3px 4px;width:auto;min-width:0;flex:1;border-radius:7px;text-align:left;}
  .cover {display:grid;place-items:center;width:34px;height:34px;flex:none;border-radius:5px;overflow:hidden;background:#ffffff14;}
  .cover img {width:100%;height:100%;object-fit:cover;}
  .metadata {display:grid;min-width:0;max-width:clamp(7rem,15vw,15rem);align-content:center;}
  .metadata :is(strong,small) {min-width:0;line-height:1.35;padding-block:1px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;}
  strong {font-size:13px;font-weight:550;} small {font-size:12px;color:var(--glass-muted);}
  @media(max-width:600px){.now-playing{order:-1;flex-basis:100%;}.metadata{max-width:none;}}
</style>
