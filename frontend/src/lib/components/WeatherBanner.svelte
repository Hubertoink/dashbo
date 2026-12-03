<script lang="ts">
  import type { WeatherBannerStyle, WeatherImage } from '$lib/weatherBanner';

  export let bannerStyle: WeatherBannerStyle;
  export let image: WeatherImage;
  export let alt = '';
  export let dashboard = false;
  export let delay = 0;
</script>

<div class="art" class:dashboard>
  <img src={`/wetterbanner/${bannerStyle}/${image}.webp`} {alt} />
  {#if image === 'regen' || image === 'schnee'}
    <span aria-hidden="true" class="precipitation" class:snow={image === 'schnee'} style:--delay={delay + 's'}></span>
  {/if}
</div>

<style>
  .art {position:absolute;inset:0;z-index:-1;isolation:isolate;border-radius:inherit;overflow:hidden;pointer-events:none;background:#35404a;}
  img {width:100%;height:100%;object-fit:cover;}
  .art::after {content:'';position:absolute;inset:0;background:linear-gradient(90deg,transparent 20%,rgb(0 0 0 / 60%) 76%,rgb(0 0 0 / 74%));}
  .dashboard::after {background:linear-gradient(90deg,rgb(0 0 0 / 74%),rgb(0 0 0 / 68%) 48%,rgb(0 0 0 / 55%));}
  @media (prefers-reduced-motion: no-preference) {
    .precipitation {
      --texture: url('../assets/banner-rain.svg');
      --fall-time: .68s;
      --wind: -13deg;
      --drift: 0px;
      position:absolute; inset:0; overflow:hidden; pointer-events:none;
    }
    .snow {
      --texture: url('../assets/banner-snow.svg');
      --fall-time: 2.9s;
      --wind: 3deg;
      --drift: 4px;
    }
    .precipitation::before, .precipitation::after {
      --tile-height: 64px;
      content:''; position:absolute; inset:calc(-1 * var(--tile-height)) -28px 0;
      background-image:var(--texture); background-size:auto var(--tile-height);
      animation:fall var(--fall-time) linear var(--delay) infinite;
    }
    .precipitation::before {
      --tile-height:48px;
      --drift:-2px;
      opacity:.48; background-position:23px 13px;
      animation-duration:calc(var(--fall-time) * 1.4);
    }
    @keyframes fall {
      from { transform:skewX(var(--wind)) translate(0, 0); }
      50% { transform:skewX(var(--wind)) translate(var(--drift), calc(var(--tile-height) / 2)); }
      to { transform:skewX(var(--wind)) translate(0, var(--tile-height)); }
    }
  }
</style>
