<script lang="ts">
  import { onMount } from 'svelte';
  import LivingField from '$lib/components/LivingField.svelte';
  import { fieldAppearance, type FieldAppearance } from '$lib/livingField/appearance';

  export let livingField: boolean;
  export let imageUrl: string;
  export let rotation: string[] = [];
  export let appearance: FieldAppearance = fieldAppearance();
  export let overlay: string;
  export let filter = '';
  export let animatePhoto = false;
  export let onPhotoChanged: (url:string)=>void = () => {};

  let mounted = false;
  let activeImage = '';
  let timer: ReturnType<typeof setInterval> | undefined;
  $: showPhoto = !livingField || appearance.overlay;
  $: if (mounted) startPhotos(showPhoto, imageUrl, rotation);
  onMount(() => {
    mounted = true;
    return () => { mounted = false; clearInterval(timer); };
  });

  function startPhotos(visible: boolean, selected: string, candidates: string[]) {
    clearInterval(timer);
    if (!visible) return;
    let index = Math.floor(Math.random()*candidates.length);
    function display(url: string) { activeImage = url; onPhotoChanged(url); }
    display(candidates[index] || selected);
    if (candidates.length>1) timer = setInterval(() => {
      index = (index + 1 + Math.floor(Math.random()*(candidates.length-1))) % candidates.length;
      display(candidates[index]);
    }, 10*60*1000);
  }
</script>

<div class="absolute inset-0 overflow-hidden pointer-events-none" aria-hidden="true">
  {#if showPhoto}
    <div class="absolute inset-0 bg-cover bg-center" class:kenburns={animatePhoto}
      style:background-image={`url('${activeImage || imageUrl}')`} style:filter={filter}></div>
  {/if}
  {#if livingField}<LivingField {appearance} />{/if}
  <div class="absolute inset-0" style:background={overlay}></div>
</div>
<style>
  @media (prefers-reduced-motion: reduce) { .kenburns { animation:none; } }
</style>
