<script lang="ts">
  import { mediaUrl, isDesktop } from '$lib/desktop';
  import type { SettingsDto } from '$lib/api';
  import LivingFieldProperties from './LivingFieldProperties.svelte';
  import type { FieldAppearance } from '$lib/livingField/appearance';
  import { DEFAULT_BACKGROUND } from '$lib/planner/preferences';
  import { animatedBackgrounds, selectedMotif, wallpaperAnimation, type BackgroundMotif } from '$lib/animatedBackgrounds';
  import AnimatedBackground from '$lib/components/AnimatedBackground.svelte';
  import LivingField from '$lib/components/LivingField.svelte';

  export let authed: boolean;
  export let settings: SettingsDto | null;

  export let backgroundRotateEnabled: boolean;
  export let backgroundAlpineCloudsEnabled: boolean;
  export let backgroundAnimationMotif: BackgroundMotif;
  export let backgroundLivingFieldEnabled: boolean;
  export let livingFieldAppearance: FieldAppearance;
  let editingField = false;
  let fileInput: HTMLInputElement;
  $: source = isDesktop() && backgroundLivingFieldEnabled ? 'field' : backgroundAlpineCloudsEnabled ? 'motifs' : 'library';
  function selectSource(next: string) {
    backgroundLivingFieldEnabled = next === 'field';
    if (next !== 'field') backgroundAlpineCloudsEnabled = next === 'motifs';
  }

  export let backgroundRotateImages: string[];
  export let toggleRotateImage: (filename: string) => void;

  export let uploadFiles: File[];
  export let savingBg: boolean;
  export let uploadProgress: number;
  export let uploadTotalLabel: string | null;
  export let uploadError: string | null;

  export let folderInputEl: HTMLInputElement | null;

  export let onChooseUploadFilesFrom: (source: 'files' | 'folder', files: FileList | null | undefined) => void;
  export let doUpload: () => void | Promise<void>;
  export let chooseBg: (filename: string) => void | Promise<void>;

  export let deletingBg: boolean;
  export let requestDeleteBg: (filename: string) => void;

  export let selectedBackground: string | null;
  function handleChooseBg(filename: string) {
    backgroundAlpineCloudsEnabled = false;
    if (backgroundRotateEnabled) toggleRotateImage(filename);
    else chooseBg(filename);
  }

  $: images = settings?.images ?? [];
  $: hasImages = images.length > 0;
  $: rotateSet = new Set(backgroundRotateImages ?? []);
  $: previewName = backgroundRotateEnabled ? (images.find(name => !rotateSet.size || rotateSet.has(name)) ?? images[0]) : selectedBackground ?? images[0];
  $: motif = selectedMotif(backgroundAnimationMotif);
  $: previewUrl = backgroundAlpineCloudsEnabled ? motif.poster : previewName ? mediaUrl(previewName) : DEFAULT_BACKGROUND;
</script>

<!-- Hintergründe -->
<div class="bg-white/5 rounded-xl p-4" id="section-background">
  <div class="font-medium mb-1">Hintergrund</div>
  <fieldset class="mode-picker" disabled={!authed || !settings || savingBg}>
    <legend class="sr-only">Hintergrundquelle</legend>
    {#each [{id:'motifs', label:'Live-Motive'}, {id:'library', label:'Eigene Medien'}, ...(isDesktop() ? [{id:'field', label:'Living Field'}] : [])] as item}
      <label class:chosen={source === item.id}>
        <input type="radio" name="dashboard-background" checked={source === item.id} on:change={() => selectSource(item.id)} />
        {item.label}
      </label>
    {/each}
  </fieldset>
  {#if isDesktop() && backgroundLivingFieldEnabled}
    <button type="button" class="field-preview" aria-label="Living Field anpassen" on:click={() => editingField = true}
      style:background-image={livingFieldAppearance.overlay ? `url('${previewUrl}')` : undefined}>
      <LivingField preview appearance={livingFieldAppearance} /><span>Anpassen</span>
    </button>
    <p class="mt-2 text-xs text-white/65">Ein animiertes Feld, das auf die Sprachsteuerung reagiert.</p>
  {/if}
  {#if !isDesktop() || !backgroundLivingFieldEnabled || livingFieldAppearance.overlay}
  {#if source === 'field'}
    <label class="source-line">Unter dem Feld
      <select bind:value={backgroundAlpineCloudsEnabled} disabled={!authed || !settings}>
        <option value={true}>Live-Motive</option><option value={false}>Eigene Medien</option>
      </select>
    </label>
  {/if}
  {#if backgroundAlpineCloudsEnabled}
    <div class="field-preview motif-preview"><AnimatedBackground {motif} />
      <select aria-label="Live-Motiv auswählen" bind:value={backgroundAnimationMotif} disabled={!authed || !settings}>
        {#each animatedBackgrounds as choice}<option value={choice.id}>{choice.label}</option>{/each}
      </select>
    </div>
  {:else}
  {#if wallpaperAnimation(previewUrl)}
    <div class="field-preview"><AnimatedBackground importedPoster={previewUrl} /></div>
  {/if}

  <div class="library-tools">
    <button type="button" on:click={() => fileInput.click()} disabled={!authed || savingBg}>Dateien wählen</button>
    <button type="button" on:click={() => folderInputEl?.click()} disabled={!authed || savingBg}>Ordner wählen</button>
    <input type="file" hidden bind:this={fileInput} accept="image/png,image/jpeg,image/webp,video/mp4,.mp4" multiple
      on:change={(e) => { onChooseUploadFilesFrom('files', e.currentTarget.files); e.currentTarget.value = ''; }} />
    <input type="file" hidden bind:this={folderInputEl} accept="image/png,image/jpeg,image/webp,video/mp4,.mp4" multiple webkitdirectory
      on:change={(e) => { onChooseUploadFilesFrom('folder', e.currentTarget.files); e.currentTarget.value = ''; }} />
    {#if uploadFiles.length}
      <button type="button" class="dashbo-primary" on:click={doUpload} disabled={!authed || savingBg}>
        {savingBg ? (uploadTotalLabel || 'Import läuft …') : `Importieren (${uploadFiles.length})`}
      </button>
    {/if}
  </div>
  <p class="hint">JPG, PNG, WebP oder MP4 · bis {isDesktop() ? 24 : 10} MB je Datei. Videos laufen ohne Ton in Schleife.</p>
  <div aria-live="polite">
    {#if savingBg}
      <div class="h-2 rounded-full bg-white/10 overflow-hidden mt-2">
        <div class="h-full bg-white/40 transition-all" style={`width: ${Math.round(uploadProgress * 100)}%`}></div>
      </div>
    {/if}

    {#if uploadError}
      <div class="text-red-400 text-xs mt-2">{uploadError}</div>
    {/if}
  </div>

  <!-- Bildergalerie -->
  {#if hasImages}
    <label class="rotation"><input type="checkbox" bind:checked={backgroundRotateEnabled} disabled={!authed} />
      Alle 10 Minuten wechseln
    </label>
    {#if backgroundRotateEnabled}<p class="hint">Die markierten Motive wechseln sich ab.</p>{/if}
    <div class="grid grid-cols-4 gap-2">
      {#each images as img}
        {@const isSelected = !backgroundAlpineCloudsEnabled && !backgroundRotateEnabled && selectedBackground === img}
        {@const isIncluded = backgroundRotateEnabled ? (rotateSet.size === 0 ? true : rotateSet.has(img)) : false}
        <div class="relative group">
          <button
            class={`w-full aspect-video rounded-lg overflow-hidden border-2 transition-all ${
              isSelected
                ? 'border-emerald-400 ring-2 ring-emerald-400/30'
                : 'border-transparent hover:border-white/30'
            }`}
            on:click={() => handleChooseBg(img)}
            disabled={!authed || savingBg || deletingBg}
            aria-label="Hintergrund auswählen"
          >
            <img class="w-full h-full object-cover" src={mediaUrl(img)} alt={img} />

            {#if wallpaperAnimation(img)}
              <span class="absolute bottom-1 left-1 rounded bg-black/70 px-1.5 text-xs text-white">Live</span>
            {/if}
            <!-- Overlay für ausgewähltes Bild -->
            {#if isSelected}
              <div class="absolute inset-0 bg-emerald-500/20 flex items-center justify-center">
                <div class="bg-emerald-500 rounded-full p-1.5">
                  <svg class="w-4 h-4 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="3">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M5 13l4 4L19 7" />
                  </svg>
                </div>
              </div>
            {/if}

            {#if backgroundRotateEnabled}
              <div class="absolute inset-0 flex items-center justify-center">
                <div
                  class={`rounded-full p-1.5 border transition-all ${
                    isIncluded ? 'bg-emerald-500/80 border-emerald-300/40' : 'bg-black/35 border-white/20'
                  }`}
                >
                  <svg class="w-4 h-4 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="3">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M5 13l4 4L19 7" />
                  </svg>
                </div>
              </div>
            {/if}
          </button>

          <!-- Delete-Button -->
          <button
            type="button"
            class="absolute top-1 right-1 h-7 w-7 rounded-md bg-black/55 hover:bg-black/70 text-white/80 grid place-items-center disabled:opacity-50 opacity-0 group-hover:opacity-100 transition-opacity"
            aria-label="Hintergrund löschen"
            on:click|stopPropagation={() => requestDeleteBg(img)}
            disabled={!authed || savingBg || deletingBg}
          >
            <svg
              width="14"
              height="14"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="M3 6h18" />
              <path d="M8 6V4h8v2" />
              <path d="M19 6l-1 14H6L5 6" />
            </svg>
          </button>
        </div>
      {/each}
    </div>

  {/if}
  {/if}
  {/if}
</div>

{#if editingField}
  <LivingFieldProperties appearance={livingFieldAppearance} imageUrl={previewUrl} primaryLabel="Übernehmen"
    onClose={() => editingField=false} onSave={value => {livingFieldAppearance=value; editingField=false;}} />
{/if}
<style>
  .field-preview span { position:absolute; right:.6rem; bottom:.6rem; padding:.25rem .55rem; background:#14191cdd; color:white; border:1px solid #ffffff42; border-radius:.4rem; font-size:.75rem; }
  .field-preview:focus-visible { outline:2px solid var(--dashbo-accent-light,#9bd9c7); outline-offset:2px; }
  .mode-picker { display:flex; flex-wrap:wrap; gap:.3rem; width:fit-content; margin:.65rem 0 1rem; padding:.25rem; border:1px solid #ffffff20; border-radius:.75rem; background:#0003; }
  .mode-picker label { display:flex; align-items:center; gap:.45rem; position:relative; padding:.5rem .85rem; border:1px solid transparent; border-radius:.5rem; color:#ffffffa8; font-size:.84rem; cursor:pointer; }
  .mode-picker label.chosen { color:var(--dashbo-accent-light,#9bd9c7); border-color:color-mix(in srgb,var(--dashbo-accent) 48%,transparent); background:color-mix(in srgb,var(--dashbo-accent) 17%,transparent); }
  .mode-picker label:focus-within { outline:2px solid var(--dashbo-accent-light,#9bd9c7); outline-offset:2px; }
  .mode-picker input { position:absolute; width:1px; height:1px; clip-path:inset(50%); }
  .field-preview { position:relative; overflow:hidden; width:100%; height:clamp(7rem,20vw,12rem); border:1px solid #ffffff20; border-radius:.65rem; background:#10141e center/cover; }
  .motif-preview select {position:absolute;left:.7rem;bottom:.7rem;max-width:90%;background:#171717eb;color:white;}
  select,.library-tools button {border:1px solid #ffffff30;border-radius:.65rem;padding:.5rem .8rem;min-height:44px;font-size:.85rem;}
  select {background:#202020;color:white;}
  .source-line,.rotation,.library-tools {display:flex;align-items:center;flex-wrap:wrap;gap:.6rem;margin:.65rem 0;}
  .source-line,.rotation {font-size:.85rem;}
  .library-tools button:hover {background:#ffffff15;}
  .hint {font-size:.76rem;color:#ffffffa6;margin:.45rem 0 .9rem;}
  .mode-picker label {min-height:44px;}
</style>
