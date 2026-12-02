<script lang="ts">
  import { onMount } from 'svelte';
  import { mountLivingField } from '$lib/livingField/mount';
  import { fieldAppearance, type FieldAppearance } from '$lib/livingField/appearance';
  import { palette } from '$lib/livingField/settings';
  import studioPoster from '$lib/assets/living-field.webp';

  export let preview = false;
  export let appearance: FieldAppearance = fieldAppearance();
  let canvas: HTMLCanvasElement;
  let renderer: ReturnType<typeof mountLivingField>;
  $: if (renderer) renderer.setAppearance(appearance.colors, appearance.opacity);
  $: studioDefault = appearance.base === '#E6E8E8' && !appearance.overlay && appearance.colors.every((c,i) => c===palette[i]) && appearance.opacity===100;
  $: fallback = studioDefault ? `url("${studioPoster}")` : [
    ['19% 23%', appearance.colors[0]], ['34% 39%', appearance.colors[1]],
    ['48% 47%', appearance.colors[2]], ['58% 60%', appearance.colors[3]],
    ['81% 24%', appearance.colors[4]], ['40% 74%', appearance.colors[5]]
  ].map(([position,color])=>`radial-gradient(ellipse at ${position},${color}b3 0%,${color}00 43%)`).join(',');
  onMount(() => {
    renderer = mountLivingField(canvas, preview, appearance.colors, appearance.opacity);
    return renderer.destroy;
  });
</script>

<div class="field-background" style:background-color={appearance.overlay ? 'transparent' : appearance.base} aria-hidden="true">
  <div class="clouds" style:opacity={appearance.opacity/100}>
    <div class="fallback" style:background-image={fallback}></div>
    <canvas bind:this={canvas} class="living-field"></canvas>
  </div>
</div>

<style>
  .field-background, .clouds, .fallback, .living-field { position:absolute; inset:0; display:block; width:100%; height:100%; pointer-events:none; }
  .fallback { background-size:cover; background-position:center; }
  .living-field { visibility:hidden; }
  .living-field:global([data-painted]) { visibility:visible; }
  .clouds:has(canvas:global([data-painted])) .fallback { visibility:hidden; }
</style>
