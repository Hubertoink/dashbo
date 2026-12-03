<script lang="ts">
  import { onMount } from 'svelte';
  import Sun from '@lucide/svelte/icons/sun';
  import Moon from '@lucide/svelte/icons/moon';
  import Cloud from '@lucide/svelte/icons/cloud';
  import CloudRain from '@lucide/svelte/icons/cloud-rain';
  import CloudLightning from '@lucide/svelte/icons/cloud-lightning';
  import CloudFog from '@lucide/svelte/icons/cloud-fog';
  import Snowflake from '@lucide/svelte/icons/snowflake';
  import type { WeatherDto } from '$lib/api';
  import { fetchWeather } from '$lib/api';
  import { currentWeatherImage, type WeatherBannerStyle } from '$lib/weatherBanner';
  import WeatherBanner from './WeatherBanner.svelte';

  export let tone: 'light' | 'dark' = 'light';
  export let bannerStyle: WeatherBannerStyle;

  let weather: WeatherDto | null = null;

  async function load() {
    try {
      weather = await fetchWeather();
    } catch {
      weather = { ok: false, error: 'weather_fetch_failed', fetchedAt: new Date().toISOString() };
    }
  }

  onMount(() => {
    void load();
    const id = setInterval(load, 10 * 60 * 1000);
    return () => clearInterval(id);
  });
  const symbols = { sonne: Sun, bewoelkung: Cloud, nebel: CloudFog, regen: CloudRain, schnee: Snowflake, gewitter: CloudLightning, 'keine-wetterdaten': Cloud };
  $: image = weather?.ok ? currentWeatherImage(weather) : null;
  $: symbol = weather?.ok && weather.icon === '01n' ? Moon : symbols[image ?? 'keine-wetterdaten'];
</script>

{#if image}<WeatherBanner {bannerStyle} {image} dashboard />{/if}
<div class="weather" class:dark={!image && tone === 'dark'} class:illustrated={!!image}>
  <span class="weather-symbol"><svelte:component this={symbol} size={29} strokeWidth={1.6}/></span>
  {#if weather?.ok && weather.temp != null}<strong>{Math.round(weather.temp)}°</strong>{/if}
  <div>
    <b>{weather?.ok ? weather.description || 'Wetter' : 'Wetter'}</b>
    <small>{weather?.ok ? weather.city ?? '' : !weather ? 'Wird geladen …' : weather.error === 'weather_not_configured' ? 'Nicht konfiguriert' : 'Nicht verfügbar'}</small>
    {#if weather?.ok && weather.stale}<small>Stand {new Date(weather.fetchedAt).toLocaleString('de-DE')}</small>{/if}
  </div>
</div>
<style>
  .weather {display:flex;align-items:center;gap:clamp(8px,1vw,17px);}
  .weather-symbol {display:grid;place-items:center;flex:none;width:52px;height:52px;border-radius:16px;background:var(--hub-hover,#ffffff1c);}
  strong {font-variant-numeric:tabular-nums;font-size:clamp(2rem,2.7vw,3rem);font-weight:550;letter-spacing:-.055em;line-height:1;}
  b,small {display:block;} b {font-weight:600;line-height:1.2;} small {font-size:.82rem;color:var(--hub-muted,#ccc);margin-top:3px;}
  .dark {color:#21242b;}
  .illustrated, .illustrated small {color:white;text-shadow:0 1px 3px #0009;}
  .illustrated .weather-symbol {background:rgb(0 0 0 / 24%);}
</style>
