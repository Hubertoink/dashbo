<script lang="ts">
  import { onMount } from 'svelte';
  import picture from '$lib/assets/voice-roehre.jpg';

  // CRT surface after the "Röhrensprung" tool: scanlines plus horizontal tube jumps with a
  // red/cyan channel split inside a moving band. `pace` sets how often jumps happen
  // (0 = never, 1 = constantly) so the voice states can differ without any text.
  export let pace = .2;
  export let strength = 1;
  export let dim = .3;

  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let restart = () => {};
  $: pace, restart();

  onMount(() => {
    const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
    const image = new Image();
    const ctx = canvas.getContext('2d')!;
    const red = document.createElement('canvas');
    const cyan = document.createElement('canvas');
    let width = 0, height = 0, ratio = 1, frame = 0, timer: ReturnType<typeof setTimeout> | undefined;
    let jump: { start: number; duration: number; band: number; amount: number; split: number; from: number; to: number } | null = null;

    function resize() {
      ratio = Math.min(2, window.devicePixelRatio || 1);
      width = canvas.width = Math.max(1, Math.round(host.clientWidth * ratio));
      height = canvas.height = Math.max(1, Math.round(host.clientHeight * ratio));
    }

    function schedule() {
      clearTimeout(timer);
      if (reducedMotion.matches || document.hidden || !image.complete || pace <= 0) return;
      const wait = 250 + (1 - Math.min(1, pace)) * (2500 + Math.random() * 6000);
      timer = setTimeout(() => {
        const up = Math.random() < .35;
        jump = {
          start: performance.now(),
          duration: 450 + Math.random() * 500,
          band: height * (.25 + Math.random() * .3),
          amount: (.5 + Math.random() * .5) * strength,
          split: (1.5 + Math.random() * 2) * ratio * strength,
          from: up ? 1.2 : -.2,
          to: up ? -.2 : 1.2
        };
        cancelAnimationFrame(frame);
        frame = requestAnimationFrame(draw);
      }, wait);
    }

    // Draw the cover-fitted image rows of the band, shifted per row, into one channel layer.
    function paintBand(layer: HTMLCanvasElement, tint: string, center: number, radius: number, offset: (d: number) => number) {
      const scale = Math.max(width / image.width, height / image.height);
      const dw = image.width * scale, dx = (width - dw) / 2, dy = (height - image.height * scale) / 2;
      const top = Math.max(0, Math.floor(center - radius)), bottom = Math.min(height, Math.ceil(center + radius));
      const lc = layer.getContext('2d')!;
      if (layer.width !== width || layer.height !== height) { layer.width = width; layer.height = height; }
      lc.globalCompositeOperation = 'source-over';
      lc.clearRect(0, 0, width, height);
      for (let y = top; y < bottom; y += 2) {
        const shift = offset((y + 1 - center) / radius);
        const sy = (y - dy) / scale;
        for (const wrap of [0, shift > 0 ? -dw : dw]) lc.drawImage(image, 0, sy, image.width, 2 / scale, dx + shift + wrap, y, dw, 2);
      }
      lc.globalCompositeOperation = 'multiply';
      lc.fillStyle = tint;
      lc.fillRect(0, top, width, bottom - top);
    }

    function draw(now: number) {
      ctx.clearRect(0, 0, width, height);
      if (!jump) return;
      const t = (now - jump.start) / jump.duration;
      if (t >= 1) { jump = null; schedule(); return; }
      const ease = t < .5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2;
      const center = (jump.from + (jump.to - jump.from) * ease) * height;
      const fade = Math.sin(Math.PI * t);
      const amount = width * .06 * jump.amount * fade;
      const envelope = (d: number) => Math.abs(d) < 1 ? (1 + Math.cos(Math.PI * d)) / 2 : 0;
      const shift = (d: number) => amount * envelope(d) * Math.cos(d * Math.PI * 1.4);
      const split = (d: number) => jump!.split * envelope(d) * fade;
      paintBand(red, '#ff0000', center, jump.band, d => shift(d) - split(d));
      paintBand(cyan, '#00ffff', center, jump.band, d => shift(d) + split(d));
      ctx.globalCompositeOperation = 'source-over';
      ctx.drawImage(red, 0, 0);
      ctx.globalCompositeOperation = 'lighter';
      ctx.drawImage(cyan, 0, 0);
      frame = requestAnimationFrame(draw);
    }

    function stop() { cancelAnimationFrame(frame); clearTimeout(timer); jump = null; ctx.clearRect(0, 0, width, height); }
    function visibility() { if (document.hidden || reducedMotion.matches) stop(); else schedule(); }

    const observer = new ResizeObserver(resize);
    observer.observe(host);
    resize();
    image.onload = schedule;
    image.src = picture;
    document.addEventListener('visibilitychange', visibility);
    reducedMotion.addEventListener('change', visibility);
    restart = () => { if (!jump) schedule(); };
    return () => {
      stop();
      observer.disconnect();
      image.onload = null;
      document.removeEventListener('visibilitychange', visibility);
      reducedMotion.removeEventListener('change', visibility);
      restart = () => {};
    };
  });
</script>

<div class="tube" bind:this={host} style:--dim={dim} aria-hidden="true">
  <div class="picture" style:background-image={`url(${picture})`}></div>
  <canvas bind:this={canvas}></canvas>
  <div class="scanlines"></div>
</div>

<style>
  .tube { position: absolute; inset: 0; z-index: -1; overflow: hidden; border-radius: inherit; background: #151515; pointer-events: none; }
  .picture { position: absolute; inset: -6%; background: center / cover no-repeat; filter: blur(.3px) contrast(1.05); animation: pan 24s ease-in-out infinite alternate; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; filter: blur(.3px) contrast(1.05); }
  .scanlines { position: absolute; inset: 0; background: repeating-linear-gradient(to bottom, transparent 0 2px, rgb(0 0 0 / 22%) 2px 3px); }
  .tube::after { content: ''; position: absolute; inset: 0; background: #000; opacity: var(--dim); }
  @keyframes pan { from { transform: translate(-3%, -2%); } to { transform: translate(3%, 2%); } }
  @media (prefers-reduced-motion: reduce) { .picture { animation: none; } }
</style>
