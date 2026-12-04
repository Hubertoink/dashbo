<script lang="ts">
  import '@fontsource-variable/raleway';
  import '../app.css';
  import { initAppFont } from '$lib/appFont';
  import { isDesktop, desktopRequest } from '$lib/desktop';
  import MusicPlayerHost from '$lib/components/MusicPlayerHost.svelte';
  import ToastHost from '$lib/components/ToastHost.svelte';
  import { onMount } from 'svelte';
  import { initPwaInstallListeners } from '$lib/pwaInstall';
  import { initAccent } from '$lib/accent';
  import { initTouchKeyboard } from '$lib/keyboard/controller';
  import { initWindowsCaption, isWindowsDesktop } from '$lib/windowsCaption';
  import WindowTitleBar from '$lib/components/WindowTitleBar.svelte';
  import KeyboardMedia from '$lib/components/KeyboardMedia.svelte';

  onMount(initAppFont);
  onMount(initAccent);
  onMount(initTouchKeyboard);
  onMount(initWindowsCaption);

  onMount(() => {
    if (!isDesktop()) { initPwaInstallListeners(); return; }
    const openArticle = (e: MouseEvent) => {
      const anchor = (e.target as Element | null)?.closest<HTMLAnchorElement>('a[href]');
      if (!anchor || !['https:', 'http:'].includes(anchor.protocol) || anchor.origin === location.origin) return;
      e.preventDefault();
      void desktopRequest('/desktop/open-article', {method:'POST', body:JSON.stringify({url:anchor.href})});
    };
    document.addEventListener('click', openArticle, true);
    return () => document.removeEventListener('click', openArticle, true);
  });
</script>

{#if !isDesktop()}<MusicPlayerHost />{/if}
<svelte:head><title>Dashbohub</title></svelte:head>
{#if isWindowsDesktop()}<WindowTitleBar />{/if}
<ToastHost />
<KeyboardMedia />
<slot />
