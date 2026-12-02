<script lang="ts">
  import { onMount } from 'svelte';
  import { beforeNavigate } from '$app/navigation';
  import { getVersion } from '@tauri-apps/api/app';
  import { Channel, invoke } from '@tauri-apps/api/core';
  import { settingsDraft } from '$lib/settingsDraft';

  type Check = {current:string; latest:string; newer:boolean; available:boolean};
  type Progress = {stage:'download'; percent:number|null} | {stage:'installing'};
  const draft = settingsDraft().state;
  let version = '', result: Check | null = null, message = '';
  let checking = false, installing = false, progress: Progress | null = null;
  let installDialog: HTMLDialogElement;
  let canCancel = false;

  onMount(() => { void getVersion().then(value => {version = value;}).catch(() => {}); });
  beforeNavigate(nav => { if (installing) nav.cancel(); });
  async function check() {
    if (checking || installing) return;
    checking = true; message = ''; result = null;
    try { result = await invoke<Check>('check_desktop_update'); version = result.current; }
    catch (e) { message = String(e); }
    finally { checking = false; }
  }
  async function install() {
    if (!result?.available || installing || $draft.count || $draft.saving) return;
    installing = true; message = ''; progress = {stage:'download', percent:null};
    installDialog.showModal();
    const channel = new Channel<Progress>();
    channel.onmessage = event => { progress = event; canCancel = event.stage === 'download'; };
    try { await invoke('install_desktop_update', {expected:result.latest, progress:channel}); }
    catch (e) { message = String(e); }
    finally { installing = false; canCancel = false; progress = null; installDialog.close(); }
  }
  async function cancelDownload() {
    if (!canCancel) return;
    canCancel = false;
    try { await invoke('cancel_desktop_update'); }
    catch (e) { message = String(e); canCancel = true; }
  }
</script>

<section class="mb-8" id="app-updates">
  <h2 class="mb-4 text-lg font-semibold text-white/90">App-Updates</h2>
  <div class="space-y-3 rounded-xl border border-white/10 bg-white/5 p-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <strong class="text-sm">Dashbohub{version ? ' ' + version : ''}</strong>
      <button type="button" class="check" disabled={checking || installing} on:click={check}>{checking ? 'Prüfung läuft …' : 'Nach Updates suchen'}</button>
    </div>
    <div aria-live="polite" class="text-sm">
      {#if message}<p role="alert">{message}</p>
      {:else if result?.available}<p>Version {result.latest} ist verfügbar. Dashbo startet nach der Installation neu.</p>
      {:else if result?.newer}<p>Version {result.latest} ist veröffentlicht. Das signierte Update für diese Installation steht noch aus.</p>
      {:else if result?.latest === version}<p>Dashbo ist auf dem neuesten Stand.</p>
      {:else if result}<p>Deine lokale Version ist neuer als die veröffentlichte Version {result.latest}.</p>{/if}
    </div>
    {#if result?.available && !installing}
      <button type="button" class="dashbo-primary px-4 py-2" on:click={install} disabled={$draft.count > 0 || $draft.saving}>Update installieren</button>
      {#if $draft.count}<p class="text-xs text-white/65">Speichere zuerst die offenen Änderungen.</p>{/if}
    {/if}
  </div>
</section>
<dialog bind:this={installDialog} aria-labelledby="update-heading" on:cancel|preventDefault={cancelDownload}>
  <h2 id="update-heading" class="mb-2 font-semibold">Dashbohub {result?.latest ?? ''} wird aktualisiert</h2>
  <p role="status">{progress?.stage === 'installing' ? 'Paket wird geprüft und installiert …' : 'Update wird heruntergeladen …'}</p>
  {#if progress?.stage === 'download'}
    <progress aria-label="Download" max="100" value={progress.percent ?? undefined}></progress> {progress.percent === null ? '' : progress.percent + ' %'}
    <div><button type="button" class="check mt-3" disabled={!canCancel} on:click={cancelDownload}>Download abbrechen</button></div>
  {/if}
</dialog>
<style>
  .check { min-height: 42px; border: 1px solid #ffffff32; border-radius: .5rem; padding: .35rem .7rem; font-size: .82rem; }
  .check:hover:enabled, .check:focus-visible { border-color: var(--dashbo-accent); }
  button:disabled { opacity:.5; }
  progress { margin-right:.4rem; width:min(65%, 18rem); accent-color:var(--dashbo-accent); }
  dialog { width:min(24rem,92vw); margin:auto; padding:1.25rem; border:1px solid #ffffff26; border-radius:.6rem; color:#f4f4f5; background:#202124; }
  dialog::backdrop { background:#08090cb3; }
</style>
