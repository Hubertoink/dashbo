<script lang="ts">
  import LivingField from '$lib/components/LivingField.svelte';
  import SideSheet from '$lib/components/SideSheet.svelte';
  import { fieldAppearance, speedRange, type FieldAppearance } from '$lib/livingField/appearance';

  export let appearance: FieldAppearance;
  export let imageUrl: string;
  export let primaryLabel = 'Speichern';
  export let onClose: () => void;
  export let onSave: (value: FieldAppearance) => void | Promise<void>;
  let value = fieldAppearance(appearance);
  let busy = false, error = '';

  async function submit() {
    busy = true;
    error = '';
    try { await onSave(fieldAppearance(value)); }
    catch(e) { error = e instanceof Error ? e.message : String(e); }
    finally { busy = false; }
  }
</script>

<SideSheet title="Living Field" subtitle="Hintergrund anpassen" icon="field" {onClose} {primaryLabel} {busy} onPrimary={submit}>
  <div class="properties">
    <div class="preview" aria-hidden="true" style:background-image={value.overlay ? `url('${imageUrl}')` : undefined}>
      <LivingField appearance={value} preview animatePreview />
    </div>
    <fieldset disabled={busy}>
      <legend>Hintergrund</legend>
      <div class="modes">
        <label class:chosen={!value.overlay}><input type="radio" name="field-base" value={false} bind:group={value.overlay} /> Farbfläche</label>
        <label class:chosen={value.overlay}><input type="radio" name="field-base" value={true} bind:group={value.overlay} /> Über Fotos</label>
      </div>
    </fieldset>
    {#if value.overlay}
      <p>Das Feld liegt über deinem Hintergrundbild oder deiner Bildrotation.</p>
    {:else}
      <div class="color-row">
        <label for="field-base-color">Grundfarbe</label>
        <button type="button" class="white" disabled={busy} on:click={() => value.base='#FFFFFF'}>Weiß</button>
        <input id="field-base-color" type="color" aria-label="Grundfarbe" disabled={busy} bind:value={value.base}/>
      </div>
    {/if}
    <label class="opacity">Deckkraft der Wolken <span>{value.opacity} %</span>
      <input type="range" min="0" max="100" step="1" disabled={busy} bind:value={value.opacity} aria-label="Deckkraft der Wolken"/>
    </label>
    <label class="opacity">Animationsgeschwindigkeit <span>{value.speed.toLocaleString('de-DE')}×</span>
      <input type="range" min={speedRange.min} max={speedRange.max} step={speedRange.step} disabled={busy}
        bind:value={value.speed} aria-label="Animationsgeschwindigkeit" aria-valuetext={value.speed.toLocaleString('de-DE') + '-fach'} />
    </label>
    <fieldset disabled={busy}>
      <legend>Wolkenfarben</legend>
      <div class="colors">
        {#each value.colors as _, i}
          <label><input type="color" aria-label={`Wolkenfarbe ${i+1}`} bind:value={value.colors[i]}/><span>{i+1}</span></label>
        {/each}
      </div>
    </fieldset>
    <button class="restore" type="button" disabled={busy} on:click={() => value=fieldAppearance()}>Standard wiederherstellen</button>
    {#if error}<p role="alert">{error}</p>{/if}
  </div>
</SideSheet>
<style>
  .properties { display:grid; gap:1.15rem; }
  .preview { position:relative; isolation:isolate; overflow:hidden; width:100%; aspect-ratio:2.4; border-radius:var(--dialog-control-radius); border:1px solid #ffffff24; background:#141718 center/cover; }
  fieldset { margin:0; padding:0; border:0; min-width:0; }
  legend, .color-row>label, .opacity { font-size:.875rem; font-weight:550; color:#f2f3f4; }
  legend { margin-bottom:.45rem; }
  .modes { display:flex; gap:.4rem; }
  .modes label { position:relative; flex:1; text-align:center; font-size:.85rem; padding:.55rem .2rem; background:#ffffff08; border:1px solid #ffffff26; border-radius:var(--dialog-control-radius); cursor:pointer; }
  .modes .chosen { background:color-mix(in srgb,var(--dashbo-accent) 24%,transparent); border-color:var(--dashbo-accent-light,#9bd9c7); }
  .modes input { position:absolute; width:1px; height:1px; clip-path:inset(50%); }
  .modes label:focus-within { outline:2px solid currentColor; outline-offset:2px; }
  .color-row, .colors { display:flex; align-items:center; gap:.5rem; }
  .color-row label { margin-right:auto; }
  .white,.restore { border:1px solid #ffffff26; border-radius:var(--dialog-control-radius); padding:.35rem .65rem; font-size:.8rem; }
  .restore { justify-self:start; }
  input[type=color] { display:block; appearance:none; padding:0; width:2.5rem; height:2.1rem; border:1px solid #ffffff40; border-radius:var(--dialog-control-radius); overflow:hidden; background:transparent; cursor:pointer; }
  input[type=color]::-webkit-color-swatch-wrapper { padding:0; } input[type=color]::-webkit-color-swatch { border:none; }
  .colors { display:grid; grid-template-columns:repeat(6,minmax(0,1fr)); }
  .colors input { width:100%; } .colors label { display:grid; gap:.25rem; text-align:center; }
  .colors span,p { color:#c6cace; font-size:.75rem; }
  .opacity { display:grid; grid-template-columns:1fr auto; gap:.4rem; }
  .opacity input { grid-column:1/-1; width:100%; accent-color:var(--dashbo-accent); }
  .properties p[role=alert] { color:#ffc5ba; }
</style>
