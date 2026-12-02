<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import SideSheet from './SideSheet.svelte';
  import ScribbleCanvas from './ScribbleCanvas.svelte';

  export let open = false;
  export let tone: 'light' | 'dark' = 'light';
  export let authorName = '';

  export let onSave: (note: {imageData:string;authorName:string}) => Promise<void>;
  let saveError = "";
  const dispatch = createEventDispatcher<{
    close: void;
  }>();

  let canvasComponent: ScribbleCanvas;
  let selectedColor = '#000000';
  let selectedSize: 'S' | 'M' | 'L' = 'M';
  let hasContent = false;
  let saving = false;

  const colors = [
    { name: 'Schwarz', value: '#000000' },
    { name: 'Weiß', value: '#FFFFFF' },
    { name: 'Rot', value: '#EF4444' },
    { name: 'Orange', value: '#F97316' },
    { name: 'Gelb', value: '#EAB308' },
    { name: 'Grün', value: '#22C55E' },
    { name: 'Blau', value: '#3B82F6' },
    { name: 'Lila', value: '#A855F7' },
    { name: 'Pink', value: '#EC4899' },
    { name: 'Cyan', value: '#06B6D4' },
  ];

  const sizes: { key: 'S' | 'M' | 'L'; width: number; label: string }[] = [
    { key: 'S', width: 2, label: 'Dünn' },
    { key: 'M', width: 5, label: 'Mittel' },
    { key: 'L', width: 12, label: 'Dick' },
  ];

  $: strokeWidth = sizes.find((s) => s.key === selectedSize)?.width ?? 5;

  function handleClose() {
    dispatch('close');
  }

  async function handleSave() {
    if (!canvasComponent || saving) return;
    saving = true;
    try {
      const imageData = canvasComponent.getImageData();
      saveError = '';
      await onSave({imageData,authorName});
    } catch (e) {
      saveError = e instanceof Error ? e.message : 'Notiz konnte nicht gespeichert werden.';
    } finally {
      saving = false;
    }
  }

  function handleUndo() {
    canvasComponent?.undo();
  }

  function handleClear() {
    canvasComponent?.clear();
    hasContent = false;
  }

  function handleChange(e: CustomEvent<boolean>) { hasContent = e.detail; }
  $: if (!open) {hasContent = false;saveError='';}

  function handleKeydown(e: KeyboardEvent) {
    if (!open || e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
    if ((e.ctrlKey || e.metaKey) && e.key === 'z') {
      e.preventDefault();
      handleUndo();
    }
  }
</script>

<svelte:window on:keydown={handleKeydown} />

{#if open}
  <SideSheet title="Neue Notiz" icon="note" {tone} onClose={handleClose} primaryLabel={saving ? 'Speichern…' : 'Notiz speichern'}
    onPrimary={handleSave} disabled={!hasContent} busy={saving}>
    <div class="sheet-form">
      <div>
        <span class="sheet-label">Zeichenfläche</span>
        <ScribbleCanvas bind:this={canvasComponent} width={480} height={345} strokeColor={selectedColor} {strokeWidth} backgroundColor="#FFFFFF" on:change={handleChange}/>
      </div>
      <fieldset><legend class="sheet-label">Stiftfarbe</legend>
        <div class="palette">{#each colors as color}
          <button type="button" class="swatch" aria-pressed={selectedColor === color.value} style:--swatch={color.value} on:click={() => selectedColor=color.value} aria-label={color.name} title={color.name}></button>
        {/each}</div>
      </fieldset>
      <fieldset><legend class="sheet-label">Strichstärke</legend>
        <div class="flex flex-wrap gap-2">{#each sizes as size}
          <button type="button" class="pen-size" aria-pressed={selectedSize === size.key} on:click={() => selectedSize=size.key}>{size.label}</button>
        {/each}</div>
      </fieldset>
      <div class="flex flex-wrap gap-2">
        <button type="button" class="pen-size" on:click={handleUndo} title="Rückgängig (Strg+Z)">Rückgängig</button>
        <button type="button" class="pen-size" on:click={handleClear} disabled={!hasContent}>Fläche leeren</button>
      </div>
      <label><span class="sheet-label">Name</span><input class="sheet-field" bind:value={authorName} placeholder="Dein Name" /></label>
      {#if saveError}<p role="alert" class="text-sm text-rose-300">{saveError}</p>{/if}
    </div>
  </SideSheet>
{/if}

<style>
  .palette {display:flex;flex-wrap:wrap;gap:6px;}
  .swatch {width:32px;height:32px;position:relative;border-radius:50%;border:1px solid transparent;}
  .swatch::after {content:"";position:absolute;inset:3px;border-radius:50%;background:var(--swatch);border:1px solid #ffffff36;}
  .swatch[aria-pressed=true] {border-color:var(--sheet-light);}
  .pen-size {padding:7px 12px;border-radius:var(--dialog-control-radius);border:1px solid #ffffff22;background:#ffffff07;color:#d0d9d4;font-size:13px;}
  .pen-size[aria-pressed=true] {background:color-mix(in srgb,var(--sheet-accent) 15%,transparent);border-color:color-mix(in srgb,var(--sheet-light) 55%,transparent);color:var(--sheet-light);}
</style>
