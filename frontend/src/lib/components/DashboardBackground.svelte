<script context="module" lang="ts">
  const rotationPeriod = 10 * 60 * 1000;
  let lastSlide: { url: string; until: number } | null = null;
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import LivingField from '$lib/components/LivingField.svelte';
  import AnimatedBackground from '$lib/components/AnimatedBackground.svelte';
  import { animatedBackgrounds, motifFocus, wallpaperAnimation } from '$lib/animatedBackgrounds';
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
  export let onPhotoChanged: ((url:string, sample?:PhotoSample | null)=>void) | undefined = undefined;

  let mounted = false;
  let activeImage = '';
  let photo: PhotoSample | null = null;
  let windows = false;
  let width = 0, height = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  $: showPhoto = !livingField || appearance.overlay;
  $: activeMotif = animatedBackgrounds.find(motif => motif.poster === activeImage);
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
      clearTimeout(timer);
      if (windows) captionColor.set(neutralCaption);
    };
  });

  async function display(url: string) {
    activeImage = url;
    onPhotoChanged?.(url);
    if (!windows && !onPhotoChanged) return;
    const sampled = await samplePhoto(url, motifFocus(animatedBackgrounds.find(motif => motif.poster === url)));
    if (!mounted || !showPhoto || activeImage !== url) return;
    photo = sampled;
    onPhotoChanged?.(url, sampled);
  }

  function startPhotos(visible: boolean, selected: string, candidates: string[]) {
    clearTimeout(timer);
    if (!visible || (!selected && !candidates.length)) {
      activeImage = '';
      photo = null;
      return;
    }
    if (candidates.length < 2) {
      void display(candidates[0] || selected);
      return;
    }

    const previous = lastSlide ? candidates.indexOf(lastSlide.url) : -1;
    let index = previous >= 0 ? previous : Math.floor(Math.random() * candidates.length);
    function showUntil(until: number) {
      const url = candidates[index];
      lastSlide = { url, until };
      void display(url);
      timer = setTimeout(advance, Math.max(0, until - Date.now()));
    }
    function advance() {
      index = (index + 1 + Math.floor(Math.random() * (candidates.length - 1))) % candidates.length;
      showUntil(Date.now() + rotationPeriod);
    }
    if (previous >= 0 && lastSlide) {
      if (lastSlide.until <= Date.now()) advance();
      else showUntil(lastSlide.until);
    } else {
      showUntil(Date.now() + rotationPeriod);
    }
  }
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />
<div class="absolute inset-0 overflow-hidden pointer-events-none" aria-hidden="true">
  {#if showPhoto && (activeMotif || wallpaperAnimation(activeImage))}
    <div class="absolute inset-0" style:filter={filter}><AnimatedBackground motif={activeMotif} importedPoster={activeImage} /></div>
  {:else if showPhoto && activeImage}
    <div class="absolute inset-0 bg-cover bg-center" class:kenburns={animatePhoto}
      style:background-image={`url('${activeImage}')`} style:filter={filter}></div>
  {/if}
  {#if livingField}<LivingField {appearance} />{/if}
  <div class="absolute inset-0" style:background={overlay}></div>
</div>
<style>
  @media (prefers-reduced-motion: reduce) { .kenburns { animation:none; } }
</style>
