<script lang="ts">
  import { onMount } from 'svelte';
  import shader from '$lib/warpEcho/field.frag?raw';
  import { EchoProgram } from '$lib/warpEcho/program.mjs';
  import { loginEcho } from '$lib/warpEcho/preset';

  let canvas: HTMLCanvasElement;
  let ready = false;

  onMount(() => {
    const motion = matchMedia('(prefers-reduced-motion: reduce)');
    let program: EchoProgram | null = null;
    let frame = 0;
    let lastDraw = 0;
    let phase = 0;

    function paint(now: number) {
      if (!program) return;
      if (!lastDraw || now - lastDraw >= 1000 / 30) {
        if (lastDraw) phase = (phase + (now - lastDraw) / 8000) % 1;
        program.draw(loginEcho, canvas.width / canvas.height, phase);
        ready = true;
        lastDraw = now;
      }
      frame = requestAnimationFrame(paint);
    }

    function refresh() {
      cancelAnimationFrame(frame);
      lastDraw = 0;
      if (motion.matches || document.hidden) { ready = false; return; }
      if (!program) {
        try { program = new EchoProgram(canvas, shader); }
        catch { ready = false; return; }
      }
      const { clientWidth: width, clientHeight: height } = canvas;
      if (!width || !height) return;
      const scale = Math.min(devicePixelRatio, 1.5, 1600 / Math.max(width, height));
      const w = Math.max(1, Math.round(width * scale));
      const h = Math.max(1, Math.round(height * scale));
      if (canvas.width !== w) canvas.width = w;
      if (canvas.height !== h) canvas.height = h;
      paint(performance.now());
    }

    function lost(event: Event) {
      event.preventDefault();
      cancelAnimationFrame(frame);
      program = null;
      ready = false;
    }
    const observer = new ResizeObserver(refresh);
    observer.observe(canvas);
    document.addEventListener('visibilitychange', refresh);
    motion.addEventListener('change', refresh);
    canvas.addEventListener('webglcontextlost', lost);
    canvas.addEventListener('webglcontextrestored', refresh);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
      document.removeEventListener('visibilitychange', refresh);
      motion.removeEventListener('change', refresh);
      canvas.removeEventListener('webglcontextlost', lost);
      canvas.removeEventListener('webglcontextrestored', refresh);
      program?.dispose();
    };
  });
</script>

<div class="echo" aria-hidden="true"><canvas bind:this={canvas} class:ready></canvas></div>

<style>
  .echo { position: absolute; inset: 0; pointer-events: none; background: #101013 url('$lib/warpEcho/still.webp') center / cover no-repeat; }
  canvas { display: block; width: 100%; height: 100%; opacity: 0; background: #101013; }
  canvas.ready { opacity: 1; }
</style>
