<script lang="ts">
  import { onMount } from 'svelte';
  import { isDesktop } from '$lib/desktop';
  import { motifFocus, wallpaperAnimation, type AnimatedBackground } from '$lib/animatedBackgrounds';

  export let motif: AnimatedBackground | undefined = undefined;
  export let importedPoster = '';
  $: poster = motif?.poster ?? importedPoster;
  $: animation = motif ? `/hintergruende/${motif.id}.webp` : wallpaperAnimation(importedPoster);
  $: focus = motifFocus(motif);

  let playing = false;
  let preferAnimatedImage = false;
  let failedVideo = '';

  function startVideo(video: HTMLVideoElement) {
    const source = video.getAttribute('src') ?? '';
    let active = true;
    video.play().catch(() => {
      if (active) failedVideo = source;
    });
    return { destroy() { active = false; } };
  }

  onMount(() => {
    // Avoid starting a GStreamer pipeline on Linux desktops without the MP4 plugins.
    preferAnimatedImage = isDesktop() && /^Linux/i.test(navigator.platform);
    const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
    function update() {
      playing = !reducedMotion.matches && !document.hidden;
    }
    update();
    reducedMotion.addEventListener('change', update);
    document.addEventListener('visibilitychange', update);
    return () => {
      reducedMotion.removeEventListener('change', update);
      document.removeEventListener('visibilitychange', update);
    };
  });
</script>

<div class="absolute inset-0 bg-cover" style:--motif-focus={`${focus.x * 100}% ${focus.y * 100}%`}
  style:background-image={`url(${poster})`} aria-hidden="true">
  {#if playing}
    {#if !motif || preferAnimatedImage || failedVideo === motif.video}
      <img class="w-full h-full object-cover" src={animation} alt="" />
    {:else}
      {#key motif.id}
        <video class="w-full h-full object-cover" src={motif.video} use:startVideo
          on:error={(event) => failedVideo = event.currentTarget.getAttribute('src') ?? ''}
          {poster} autoplay muted loop playsinline></video>
      {/key}
    {/if}
  {/if}
</div>

<style>
  div { background-position: var(--motif-focus); }
  video, img { object-position: var(--motif-focus); }
</style>
