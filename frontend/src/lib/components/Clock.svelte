<script lang="ts">
  import { onDestroy } from 'svelte';
  import { clockStyleClasses, type ClockStyle } from '$lib/clockStyle';

  export let tone: 'light' | 'dark' = 'light';
  export let style: ClockStyle | null = null;
  export let showDate = false;

  let now = new Date();

  const id = setInterval(() => {
    now = new Date();
  }, 1000);

  onDestroy(() => clearInterval(id));

  $: time = now.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' });
  $: date = showDate ? now.toLocaleDateString('de-DE', { weekday: 'long', day: 'numeric', month: 'long' }) : '';
</script>

<div class={`${tone === 'dark' ? 'text-shadow-light' : 'text-shadow'} select-none`}>
  {#if showDate}<div class="date">{date}</div>{/if}
  <div class={`${clockStyleClasses(style)} text-[92px] leading-none md:text-[120px]`} class:standby-time={showDate}>{time}</div>
</div>

<style>
  .date { margin-bottom: .3em; font-weight: 600; letter-spacing: .025em; font-size: clamp(1.05rem, 2.2vw, 1.5rem); }
  .standby-time { font-size: clamp(4rem, min(11vw, 16dvh), 7.5rem); font-variant-numeric: tabular-nums; }
</style>
