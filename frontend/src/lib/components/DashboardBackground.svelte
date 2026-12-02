<script lang="ts">
  import { onMount } from 'svelte';
  import LivingField from '$lib/components/LivingField.svelte';
  import { fieldAppearance, type FieldAppearance } from '$lib/livingField/appearance';
  import { samplePhoto, topEdgeColor, type PhotoSample } from '$lib/backgroundPhoto';
  import { captionColor, isWindowsDesktop, neutralCaption, tintCaption } from '$lib/windowsCaption';

  export let livingField: boolean;
  export let imageUrl: string;
  export let rotation: string[] = [];
  export let appearance: FieldAppearance = fieldAppearance();
  export let overlay: string;
  export let filter = '';
  export let animatePhoto = false;
  export let captionTint: number;
  export let onPhotoChanged: ((url:string, tone?:'light'|'dark')=>void) | undefined = undefined;

  let mounted = false;
  let activeImage = '';
  let photo: PhotoSample | null = null;
  let windows = false;
  let width = 0, height = 0;
  let timer: ReturnType<typeof setInterval> | undefined;
  $: showPhoto = !livingField || appearance.overlay;
  $: if (mounted) startPhotos(showPhoto, imageUrl, rotation);
  $: if (windows) {
    const color = showPhoto ? (photo && topEdgeColor(photo, width, height)) : parseInt(appearance.base.slice(1), 16);
    captionColor.set(color === null ? neutralCaption : tintCaption(color, captionTint));
  }
  onMount(() => {
    windows = isWindowsDesktop();
    mounted = true;
    return () => {
      mounted = false;
      clearInterval(timer);
      if (windows) captionColor.set(neutralCaption);
    };
  });

  async function display(url: string) {
    activeImage = url;
    onPhotoChanged?.(url);
    if (!windows && !onPhotoChanged) return;
    const sampled = await samplePhoto(url);
    if (!mounted || !showPhoto || activeImage !== url) return;
    photo = sampled;
    onPhotoChanged?.(url, sampled?.tone ?? 'light');
  }

  function startPhotos(visible: boolean, selected: string, candidates: string[]) {
    clearInterval(timer);
    if (!visible) return;
    let index = Math.floor(Math.random()*candidates.length);
    void display(candidates[index] || selected);
    if (candidates.length>1) timer = setInterval(() => {
      index = (index + 1 + Math.floor(Math.random()*(candidates.length-1))) % candidates.length;
      void display(candidates[index]);
    }, 10*60*1000);
  }
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />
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
