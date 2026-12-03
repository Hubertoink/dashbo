<script lang="ts">
  import { onMount } from 'svelte';
  import WeatherBanner from './WeatherBanner.svelte';
  import { fetchForecast, type ForecastDto } from '$lib/api';
  import { weatherGroup, type WeatherBannerStyle } from '$lib/weatherBanner';

  export let compact = false;
  export let standby = false;
  export let bannerStyle: WeatherBannerStyle = 'landschaft';
  export let showBanners = false;
  $: illustrated = (standby || showBanners) && bannerStyle !== 'aus';
  $: small = compact && !standby;

  let forecast: ForecastDto | null = null;

  async function load() {
    try {
      forecast = await fetchForecast();
    } catch {
      forecast = { ok: false, error: 'forecast_fetch_failed', fetchedAt: new Date().toISOString() };
    }
  }

  onMount(() => {
    void load();
    const id = setInterval(load, 30 * 60 * 1000);
    return () => clearInterval(id);
  });

  const fullDay = new Intl.DateTimeFormat('de-DE', { weekday: 'long' });
  const shortDay = new Intl.DateTimeFormat('de-DE', { weekday: 'short' });
</script>

<div class="text-white text-shadow select-none" class:modal-forecast={showBanners}>
  {#if forecast?.ok}
    <div class={small ? 'space-y-1.5' : illustrated ? 'space-y-2' : 'space-y-3'}>
      {#if forecast.city}
        <div class="text-left {small ? 'text-sm' : 'text-lg'} font-semibold tracking-wide opacity-80">{forecast.city}</div>
      {/if}
      {#if forecast.stale}<div class="text-xs opacity-70">Stand {new Date(forecast.fetchedAt).toLocaleString('de-DE')}</div>{/if}
      {#each small ? forecast.days.slice(0, 5) : forecast.days as day, index (day.date)}
        {@const group = weatherGroup(day.code)}
        {@const date = new Date(day.date + 'T00:00:00')}
        <div class={illustrated ? 'banner-row' : `flex items-center ${small ? 'gap-2' : 'gap-4'}`}>
          <time datetime={day.date} class="{illustrated ? 'text-sm' : small ? 'w-7 text-xs' : 'w-9 text-sm'} font-medium opacity-80">{(illustrated ? fullDay : shortDay).format(date)}</time>
          {#if !illustrated}<span class={small ? 'text-base' : 'text-xl'}>{group.icon}</span>{/if}
          <div class="flex items-baseline gap-1" class:banner={illustrated}>
            {#if illustrated}
              <WeatherBanner {bannerStyle} image={group.image} alt={day.description || group.label} delay={-0.37 * (index + 1)} />
            {/if}
            <span class="sr-only">Höchsttemperatur</span>
            <span class="{small ? 'text-sm' : 'text-lg'} font-semibold">{day.tempMax != null ? Math.round(day.tempMax) : '--'}°</span>
            <span class="sr-only">Tiefsttemperatur</span>
            <span class="{small ? 'text-xs' : 'text-sm'} {illustrated ? 'opacity-90' : 'opacity-60'}">{day.tempMin != null ? Math.round(day.tempMin) : '--'}°</span>
          </div>
        </div>
      {/each}
    </div>
  {:else}
    <div class="{illustrated ? 'text-base' : 'text-sm'} opacity-60">Vorhersage nicht verfügbar</div>
  {/if}
</div>

<style>
  .banner-row {
    display: grid;
    grid-template-columns: 5rem minmax(0, 1fr);
    align-items: center;
    gap: .5rem;
    max-width: 16.5rem;
  }
  .modal-forecast .banner-row {max-width:none;}
  .banner {
    position: relative;
    isolation: isolate;
    overflow: hidden;
    border-radius: .45rem;
    background: #39424b;
    color: white;
    text-shadow: 0 1px 3px #000;
    font-variant-numeric: tabular-nums;
    justify-content: flex-end;
    align-items: baseline;
    align-content: center;
    flex-wrap: wrap;
    height: clamp(2.15rem, 5vh, 2.85rem);
    padding-inline: .5rem;
  }
</style>
