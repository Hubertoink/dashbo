<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import Minus from '@lucide/svelte/icons/minus';
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import SideSheet from './SideSheet.svelte';
  import SheetIcon from './SheetIcon.svelte';
  import ScribbleCanvas from './ScribbleCanvas.svelte';

  export let open = false;
  export let tone: 'light' | 'dark' = 'light';
  export let authorName = '';
  let draftName = '';
  $: if (!open) draftName = authorName;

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
      await onSave({ imageData, authorName: draftName.trim() });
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
    <label slot="titleField" class="note-name">
      <input class="sheet-title-input" aria-label="Name" placeholder="Neue Notiz" maxlength="100"
        bind:value={draftName} disabled={saving} data-sheet-focus />
      <SheetIcon name="edit" size={16} />
    </label>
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
          <button type="button" class="pen-size icon" aria-label={size.label} title={size.label} aria-pressed={selectedSize === size.key} on:click={() => selectedSize=size.key}>
            <Minus size={26} strokeWidth={size.width / 2 + 0.5} aria-hidden="true" />
          </button>
        {/each}</div>
      </fieldset>
      <div class="flex flex-wrap gap-2">
        <button type="button" class="pen-size icon" on:click={handleUndo} aria-label="Rückgängig" title="Rückgängig (Strg+Z)">
          <Undo2 size={20} aria-hidden="true" />
        </button>
        <button type="button" class="pen-size" on:click={handleClear} disabled={!hasContent}>Fläche leeren</button>
      </div>
      {#if saveError}<p role="alert" class="text-sm text-rose-300">{saveError}</p>{/if}
    </div>
  </SideSheet>
{/if}

<style>
  .note-name { position: relative; display: flex; align-items: center; }
  .sheet-title-input {
    width: 100%; min-width: 0; padding: 8px 26px 8px 0;
    border: 0; border-bottom: 1px solid var(--glass-field-edge); background: transparent;
    color: inherit; font-size: clamp(21px, 3vw, 23px); font-weight: 640; letter-spacing: -.035em;
    line-height: 1.2; text-overflow: ellipsis;
  }
  .note-name .sheet-title-input::placeholder { color: inherit; }
  .note-name :global(svg) { position: absolute; right: 4px; color: var(--glass-muted); pointer-events: none; }
  .palette {display:flex;flex-wrap:wrap;gap:6px;}
  .swatch {width:32px;height:32px;position:relative;border-radius:50%;border:1px solid transparent;}
  .swatch::after {content:"";position:absolute;inset:3px;border-radius:50%;background:var(--swatch);border:1px solid #ffffff36;}
  .swatch[aria-pressed=true] {border-color:var(--sheet-light);}
  .pen-size {padding:7px 12px;border-radius:var(--dialog-control-radius);border:1px solid #ffffff22;background:#ffffff07;color:#d0d9d4;font-size:13px;}
  .pen-size[aria-pressed=true] {background:color-mix(in srgb,var(--sheet-accent) 15%,transparent);border-color:color-mix(in srgb,var(--sheet-light) 55%,transparent);color:var(--sheet-light);}
  .pen-size.icon {display:inline-grid;place-items:center;width:44px;height:44px;padding:0;}
</style>
