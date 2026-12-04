<script lang="ts">
  import Music2 from '@lucide/svelte/icons/music-2';
  import Play from '@lucide/svelte/icons/play';
  import Pause from '@lucide/svelte/icons/pause';
  import SkipForward from '@lucide/svelte/icons/skip-forward';
  import { coverArt, musoPlayback, transport } from '$lib/stores/muso';
  import { pushToast } from '$lib/stores/toast';
  let busy = false;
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
  <div class="now-playing" data-muso-widget role="group" aria-label="Musikwiedergabe">
    <button class="track" type="button" aria-label="Muso öffnen" title="Muso öffnen" disabled={busy} on:click={() => run('open')}>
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
  <button type="button" aria-label="Muso öffnen" title="Muso öffnen" disabled={busy} on:click={() => run('open')}><Music2 size={18}/></button>
{/if}
<style>
  .now-playing {display:flex;align-items:center;gap:2px;max-width:100%;padding:2px 3px;border-radius:10px;background:color-mix(in srgb,currentColor 8%,transparent);}
  button {display:grid;place-items:center;width:40px;height:40px;border-radius:50%;color:var(--week-ink);flex:none;}
  button:hover {background:color-mix(in srgb,currentColor 10%,transparent);}
  button:disabled {opacity:.5;}
  .track {display:flex;min-height:40px;height:auto;gap:9px;padding:3px 4px;width:auto;min-width:0;flex:1;border-radius:7px;text-align:left;}
  .cover {display:grid;place-items:center;width:34px;height:34px;flex:none;border-radius:5px;overflow:hidden;background:#ffffff14;}
  .cover img {width:100%;height:100%;object-fit:cover;}
  .metadata {display:grid;min-width:0;max-width:clamp(7rem,15vw,15rem);align-content:center;}
  .metadata :is(strong,small) {min-width:0;line-height:1.35;padding-block:1px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;}
  strong {font-size:13px;font-weight:550;} small {font-size:12px;color:var(--week-muted);}
  @media(max-width:600px){.now-playing{order:-1;flex-basis:100%;}.metadata{max-width:none;}}
</style>
