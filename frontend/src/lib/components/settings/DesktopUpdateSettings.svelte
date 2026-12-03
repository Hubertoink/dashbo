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
      <div class="controls">
        <button bind:this={action} type="button" class="liquid" class:working={installing}
          class:indeterminate={downloading && percent === null} class:filled={percent === 100}
          style:--fill-offset={(percent ?? 0) - 100 + '%'}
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
          <button type="button" class="cancel" aria-label="Download abbrechen" title="Download abbrechen"
            disabled={!downloadStarted || cancelling} on:click={cancelDownload}><X size={18} /></button>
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
  .controls { display:flex; align-items:center; gap:.45rem; max-width:100%; }
  .liquid,.cancel {
    min-height:44px; border:1px solid #ffffffbd; border-radius:12px;
    color:#212333; background:linear-gradient(165deg,#fff,#e3e5ef 70%,#f2f1f7);
    box-shadow:inset 0 1px 1px #fff,0 3px 12px #08081336;
  }
  .liquid {
    position:relative; isolation:isolate; overflow:hidden; width:11.5rem; min-width:0; padding:.55rem 1rem;
    font-size:.875rem; font-weight:600; font-variant-numeric:tabular-nums;
    transition:transform 180ms ease-out;
  }
  .liquid::before {
    content:''; position:absolute; inset:0; z-index:-1;
    background:radial-gradient(ellipse at 12% 100%,#e7a9dc,transparent 58%),
      radial-gradient(ellipse at 72% 0%,#a7c7ff,transparent 66%),linear-gradient(110deg,#c8aff6,#95c9ff);
    mask-image:linear-gradient(90deg,black 90%,transparent);
    transform:translateX(-100%);
  }
  .liquid.working { outline:2px solid #81b9ff; outline-offset:2px; }
  .liquid.working::before { transform:translateX(var(--fill-offset)); transition:transform 240ms cubic-bezier(.2,.8,.2,1); }
  .liquid.filled::before { mask-image:none; }
  .liquid.indeterminate::before { transform:translateX(-70%); opacity:.38; animation:breathe 1.4s ease-in-out infinite alternate; }
  .liquid strong { font-weight:700; margin-inline-end:.25em; }
  .liquid:enabled:hover,.cancel:enabled:hover { box-shadow:inset 0 0 0 2px #fff,0 4px 14px #10122466; }
  .liquid:enabled:active { transform:scale(.98); }
  button:disabled:not(.working) { opacity:.62; }
  .cancel { display:grid; place-items:center; width:44px; flex:none; }
  @keyframes breathe { to { opacity:.7; } }
  @media (prefers-reduced-motion:reduce) {
    .liquid,.liquid.working::before { transition:none; }
    .liquid.indeterminate::before { animation:none; }
  }
</style>
