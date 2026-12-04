<script lang="ts">
  import { onMount } from 'svelte';
  import { motifFocus, type AnimatedBackground } from '$lib/animatedBackgrounds';

  export let motif: AnimatedBackground;
  $: focus = motifFocus(motif);

  let playing = false;
  onMount(() => {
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
  style:background-image={`url(${motif.poster})`} aria-hidden="true">
  {#if playing}
    <video class="w-full h-full object-cover" src={motif.video}
      poster={motif.poster} autoplay muted loop playsinline></video>
  {/if}
</div>

<style>
  div { background-position: var(--motif-focus); }
  video { object-position: var(--motif-focus); }
</style>
