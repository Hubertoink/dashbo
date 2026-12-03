<script lang="ts">
  import { mediaUrl, isDesktop } from '$lib/desktop';
  import type { SettingsDto } from '$lib/api';
  import LivingFieldProperties from './LivingFieldProperties.svelte';
  import type { FieldAppearance } from '$lib/livingField/appearance';
  import { DEFAULT_BACKGROUND } from '$lib/planner/preferences';
  import { animatedBackgrounds, selectedMotif, type BackgroundMotif } from '$lib/animatedBackgrounds';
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
  {#if isDesktop()}
    <fieldset class="mode-picker" disabled={!authed || !settings}>
      <legend class="sr-only">Dashboard-Hintergrund</legend>
      <label class:chosen={!backgroundLivingFieldEnabled}>
        <input type="radio" name="dashboard-background" bind:group={backgroundLivingFieldEnabled} value={false} />
        <svg aria-hidden="true" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="9" cy="9.5" r="1.5"/><path d="m4 17 4-4 3 3 4-6 6 7"/></svg>
        Bilder
      </label>
      <label class:chosen={backgroundLivingFieldEnabled}>
        <input type="radio" name="dashboard-background" bind:group={backgroundLivingFieldEnabled} value={true} on:click={() => { if (backgroundLivingFieldEnabled) editingField=true; }} />
        <svg aria-hidden="true" viewBox="0 0 24 24"><path d="M2 12c4 0 3-7 7-7s3 14 7 14 3-7 6-7M2 16c4 0 5-6 8-6s3 5 6 5 3-7 6-7"/></svg>
        Living Field
      </label>
    </fieldset>
  {/if}
  {#if isDesktop() && backgroundLivingFieldEnabled}
    <button type="button" class="field-preview" aria-label="Living Field anpassen" on:click={() => editingField = true}
      style:background-image={livingFieldAppearance.overlay ? `url('${previewUrl}')` : undefined}>
      <LivingField preview appearance={livingFieldAppearance} /><span>Anpassen</span>
    </button>
    <p class="mt-2 text-xs text-white/65">Ein animiertes Feld, das auf die Sprachsteuerung reagiert.</p>
  {/if}
  {#if !isDesktop() || !backgroundLivingFieldEnabled || livingFieldAppearance.overlay}
  <label class="flex items-center gap-2 text-sm my-3 cursor-pointer">
    <input type="checkbox" class="rounded bg-white/10 border-0" bind:checked={backgroundAlpineCloudsEnabled}
      disabled={!authed || !settings} />
    Animierter Hintergrund
  </label>
  {#if backgroundAlpineCloudsEnabled}
    <fieldset class="mode-picker" disabled={!authed || !settings}>
      <legend class="sr-only">Animiertes Motiv</legend>
      {#each animatedBackgrounds as choice}
        <label class:chosen={choice.id === backgroundAnimationMotif}>
          <input type="radio" name="animation-motif" bind:group={backgroundAnimationMotif} value={choice.id} />
          {choice.label}
        </label>
      {/each}
    </fieldset>
    <div class="field-preview"><AnimatedBackground {motif} /></div>
  {:else}
  <p class="text-xs text-white/50 mb-4">
    Lade Bilder hoch und wähle eines als Hintergrund aus. Du kannst auch den Zufallsmodus aktivieren.
  </p>

  <!-- Zufallsmodus -->
  <div class="bg-white/5 rounded-lg p-3 mb-4">
    <div class="flex items-center justify-between gap-3">
      <div class="flex-1">
        <label class="flex items-center gap-2 text-sm text-white/90 cursor-pointer">
          <input
            type="checkbox"
            class="rounded bg-white/10 border-0 cursor-pointer"
            bind:checked={backgroundRotateEnabled}
            disabled={!authed}
          />
          Zufälliger Wechsel
        </label>
        <p class="text-xs text-white/50 mt-1 ml-6">
          {#if backgroundRotateEnabled}
            Das Hintergrundbild wechselt automatisch alle 10 Minuten zufällig.
          {:else}
            Das ausgewählte Bild wird dauerhaft als Hintergrund verwendet.
          {/if}
        </p>
      </div>

    </div>

  </div>

  <!-- Upload-Bereich -->
  <div class="mb-4">
    <div class="text-xs text-white/70 font-medium mb-2">Bilder hochladen</div>
    <div class="flex flex-wrap gap-2">
      <input
        class="min-w-0 max-w-full flex-[1_1_12rem] text-sm text-white/70 file:mr-3 file:rounded-lg file:border-0 file:bg-white/10 file:px-3 file:py-1.5 file:text-white file:text-sm file:hover:bg-white/15 file:cursor-pointer"
        type="file"
        accept="image/png,image/jpeg,image/webp"
        multiple
        on:change={(e) => onChooseUploadFilesFrom('files', (e.currentTarget as HTMLInputElement).files)}
        disabled={!authed}
      />

      <button
        class="h-9 px-3 rounded-lg bg-white/10 hover:bg-white/15 text-sm font-medium disabled:opacity-50 transition-colors"
        type="button"
        on:click={() => folderInputEl?.click()}
        disabled={!authed}
      >
        Ordner
      </button>

      <input
        class="hidden"
        bind:this={folderInputEl}
        type="file"
        accept="image/png,image/jpeg,image/webp"
        multiple
        webkitdirectory
        on:change={(e) => onChooseUploadFilesFrom('folder', (e.currentTarget as HTMLInputElement).files)}
        disabled={!authed}
      />

      <button
        class={`h-9 px-4 rounded-lg text-sm font-medium disabled:opacity-50 transition-colors ${
          uploadFiles.length > 0 && !savingBg
            ? 'dashbo-primary'
            : 'bg-white/20 hover:bg-white/25'
        }`}
        on:click={doUpload}
        disabled={!authed || uploadFiles.length === 0 || savingBg}
      >
        Upload
      </button>
    </div>

    <div class="flex items-center justify-between text-xs text-white/50 mt-2">
      <div>
        {uploadFiles.length > 0
          ? `${uploadFiles.length} Datei(en) ausgewählt`
          : 'Einzelne Bilder oder einen Ordner auswählen'}
      </div>
      {#if savingBg && uploadTotalLabel}
        <div>{uploadTotalLabel}</div>
      {/if}
    </div>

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
    <div class="mb-2 flex items-center justify-between">
      <div class="text-xs text-white/70 font-medium">
        {#if backgroundRotateEnabled}
          Bilder für Zufallsmodus ({images.length}) – anklicken zum (De-)Aktivieren
        {:else}
          Bild auswählen ({images.length})
        {/if}
      </div>

    </div>

    <div class="grid grid-cols-4 gap-2">
      {#each images as img}
        {@const isSelected = !backgroundRotateEnabled && selectedBackground === img}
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
            aria-label="Bild löschen"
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

    {#if backgroundRotateEnabled}
      <p class="text-xs text-white/40 mt-3 text-center">
        Im Zufallsmodus wird kein einzelnes Bild als "ausgewählt" markiert.
      </p>
    {/if}
  {:else}
    <div class="text-xs text-white/50 py-4 text-center border border-dashed border-white/10 rounded-lg">
      Noch keine Hintergründe hochgeladen.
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
  .mode-picker svg { width:1rem; height:1rem; fill:none; stroke:currentColor; stroke-width:1.55; stroke-linecap:round; stroke-linejoin:round; }
  .field-preview { position:relative; overflow:hidden; width:100%; height:clamp(7rem,20vw,12rem); border:1px solid #ffffff20; border-radius:.65rem; background:#10141e center/cover; }
</style>
