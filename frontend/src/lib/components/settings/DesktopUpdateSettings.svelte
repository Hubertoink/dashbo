<script lang="ts">
  import { onMount, tick } from 'svelte';
  import X from '@lucide/svelte/icons/x';
  import { beforeNavigate } from '$app/navigation';
  import { getVersion } from '@tauri-apps/api/app';
  import { Channel, invoke } from '@tauri-apps/api/core';
  import { settingsDraft } from '$lib/settingsDraft';

  type Check = {current:string; latest:string; newer:boolean; available:boolean};
  type Progress = {stage:'download'; percent:number|null} | {stage:'installing'};
  const draft = settingsDraft().state;
  let version = '', result: Check | null = null, message = '';
  export let installing = false;
  let checking = false, progress: Progress | null = null;
  let downloadStarted = false, cancelling = false;
  let action: HTMLButtonElement;
  $: downloading = progress?.stage === 'download';
  $: percent = progress?.stage === 'installing' ? 100 : progress?.percent ?? null;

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
    const channel = new Channel<Progress>();
    channel.onmessage = event => {
      if (!installing) return;
      progress = event;
      downloadStarted = event.stage === 'download';
    };
    try {
      await invoke('install_desktop_update', {expected:result.latest, progress:channel});
      message = 'Update installiert. Dashbo startet neu.';
      result = null;
    } catch (e) {
      message = String(e);
      if (!cancelling) result = null;
    } finally {
      installing = false; downloadStarted = false; cancelling = false; progress = null;
      await tick();
      action?.focus({preventScroll:true});
    }
  }
  async function cancelDownload() {
    if (!downloadStarted || cancelling) return;
    cancelling = true;
    try { await invoke('cancel_desktop_update'); }
    catch (e) { message = String(e); cancelling = false; }
  }
</script>

<svelte:window on:keydown={event => { if (event.key === 'Escape' && downloading) void cancelDownload(); }} />
<section class="mb-8" id="app-updates">
  <h2 class="mb-4 text-lg font-semibold text-white/90">App-Updates</h2>
  <div class="space-y-3 rounded-xl border border-white/10 bg-white/5 p-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <strong class="text-sm">Dashbohub{version ? ' ' + version : ''}</strong>
      <div class="update-control" class:working={installing} style:--progress={(percent ?? 0) + '%'}>
        {#if installing}
          <div class="wave" class:indeterminate={percent === null} class:full={percent === 100} aria-hidden="true"></div>
        {/if}
        <button bind:this={action} type="button" class="update-action"
          disabled={checking || installing || (result?.available && ($draft.count > 0 || $draft.saving))}
          on:click={() => result?.available ? install() : check()}>
          <span>
            {#if progress?.stage === 'installing'}Wird installiert …
            {:else if cancelling}Wird abgebrochen …
            {:else if downloading}Download{percent === null ? ' …' : ' · ' + percent + ' %'}
            {:else if checking}Suche läuft …
            {:else if result?.available}<strong>{result.latest}</strong> Download
            {:else}Nach Updates suchen{/if}
          </span>
        </button>
        {#if downloading}
          <button type="button" class="cancel-download" aria-label="Download abbrechen" title="Download abbrechen"
            disabled={!downloadStarted || cancelling} on:click={cancelDownload}><X size={16} /></button>
        {/if}
      </div>
    </div>
    <div aria-live="polite" class="text-sm">
      {#if message}<p role="alert">{message}</p>
      {:else if progress?.stage === 'installing'}<p>Das Paket wird installiert. Dashbo startet danach neu.</p>
      {:else if downloading}<p class="sr-only">Update wird heruntergeladen.</p>
      {:else if result?.available}<p>Version {result.latest} ist verfügbar. Dashbo startet nach der Installation neu.</p>
      {:else if result?.newer}<p>Version {result.latest} ist veröffentlicht. Das signierte Update für diese Installation steht noch aus.</p>
      {:else if result?.latest === version}<p>Dashbo ist auf dem neuesten Stand.</p>
      {:else if result}<p>Deine lokale Version ist neuer als die veröffentlichte Version {result.latest}.</p>{/if}
    </div>
    {#if downloading}<progress class="sr-only" aria-label="Update herunterladen" max="100" value={percent ?? undefined}></progress>{/if}
    {#if result?.available && $draft.count}<p class="text-xs text-white/65">Speichere zuerst die offenen Änderungen.</p>{/if}
  </div>
</section>
<style>
  .update-control {
    display:flex; position:relative; isolation:isolate; overflow:hidden;
    width:12.75rem; max-width:100%; min-height:44px; border-radius:999px;
    color:#171719; background:#fff; font-size:.875rem; font-weight:600; font-variant-numeric:tabular-nums;
  }
  .working { color:#fff; background:#26262c; }
  .update-action { flex:1; min-width:0; padding:.55rem .75rem; border-radius:inherit; }
  .update-action:enabled:hover { background:#eee; }
  .cancel-download {
    position:relative; display:grid; place-items:center; flex:0 0 44px;
    border-radius:0 999px 999px 0; color:inherit;
  }
  .cancel-download::before {
    content:''; position:absolute; left:0; height:16px; width:1px; background:#ffffff40;
  }
  .cancel-download:enabled:hover { background:#ffffff20; }
  .cancel-download:disabled,.update-control:not(.working) button:disabled { opacity:.55; }
  button:focus-visible { outline:2px solid currentColor; outline-offset:-4px; }
  .wave {
    position:absolute; z-index:-1; inset:0 auto 0 0; width:var(--progress); pointer-events:none;
    background:#50586c;
    mask:linear-gradient(#000 0 0) left / max(0px, calc(100% - 9px)) 100% no-repeat,
      url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='44' viewBox='0 0 10 44'%3E%3Cpath d='M0 0H5Q14 11 5 22T5 44H0Z'/%3E%3C/svg%3E") right 0 top 0 / 10px 44px repeat-y;
    transition:width 240ms ease-out; animation:ripple 1.8s linear infinite;
  }
  .wave::before {
    content:''; position:absolute; inset:0;
    background: url('../../assets/voice-roehre.jpg') center / 230px auto,
      linear-gradient(110deg,#343844 10%,#78677f 35%,#527285 52%,#454858 72%,#78677f);
    background-size:230px auto,260px 100%; background-blend-mode:soft-light;
    animation:current 5s ease-in-out infinite alternate;
  }
  .wave.full { mask:none; }
  .wave.indeterminate { width:42%; animation:ripple 1.8s linear infinite, travel 2.2s ease-in-out infinite alternate; }
  @keyframes ripple { to { mask-position:left, right 0 top 44px; } }
  @keyframes current { to { background-position:65% 60%,100px 0; } }
  @keyframes travel { to { transform:translateX(138%); } }
  @media (prefers-reduced-motion:reduce) {
    .wave,.wave::before,.wave.indeterminate { transition:none; animation:none; }
  }
</style>
