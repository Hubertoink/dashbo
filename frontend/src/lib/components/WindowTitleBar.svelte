<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Expand from '@lucide/svelte/icons/expand';
  import Shrink from '@lucide/svelte/icons/shrink';
  import Minus from '@lucide/svelte/icons/minus';
  import Square from '@lucide/svelte/icons/square';
  import Copy from '@lucide/svelte/icons/copy';
  import X from '@lucide/svelte/icons/x';
  import { captionColor } from '$lib/windowsCaption';

  const win = getCurrentWindow();
  let fullscreen = false, maximized = false, switching = false, revealed = false;
  let mounted = false, revision = 0;
  let wheelTimer: ReturnType<typeof setTimeout> | undefined;
  $: background = '#' + $captionColor.toString(16).padStart(6, '0');
  $: foreground = captionInk($captionColor);

  function captionInk(rgb: number) {
    const linear = (shift: number) => {
      const value = ((rgb >> shift) & 255) / 255;
      return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
    };
    return 0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0) > 0.179 ? '#000' : '#fff';
  }

  async function sync() {
    const current = ++revision;
    const [full, max] = await Promise.all([win.isFullscreen(), win.isMaximized()]);
    if (!mounted || current !== revision) return;
    if (fullscreen !== full) revealed = false;
    fullscreen = full;
    maximized = max;
    document.documentElement.dataset.windowBar = full ? 'fullscreen' : 'window';
  }

  async function toggleFullscreen() {
    if (switching) return;
    switching = true;
    try {
      await win.setFullscreen(!(await win.isFullscreen()));
      await sync();
    } finally { switching = false; }
  }

  function onKey(event: KeyboardEvent) {
    if (event.key !== 'F11') return;
    event.preventDefault();
    if (!event.repeat) void toggleFullscreen();
  }

  function revealAtEdge(event: PointerEvent) {
    if (!fullscreen) return;
    if (event.clientY <= 5 || (revealed && event.clientY <= 32)) {
      clearTimeout(wheelTimer);
      wheelTimer = undefined;
      revealed = true;
    } else if (event.clientY > 34 && !wheelTimer) revealed = false;
  }

  function scrollToTop(event: WheelEvent) {
    if (!fullscreen || event.deltaY >= 0) return;
    const scroller = event.composedPath().find((node): node is HTMLElement =>
      node instanceof HTMLElement && node.scrollHeight > node.clientHeight &&
      /^(auto|scroll)$/.test(getComputedStyle(node).overflowY)
    ) ?? document.scrollingElement;
    if (event.clientY > 32 && scroller && scroller.scrollTop + event.deltaY > 0) return;
    revealed = true;
    clearTimeout(wheelTimer);
    wheelTimer = undefined;
    if (event.clientY > 32) wheelTimer = setTimeout(() => { revealed = false; wheelTimer = undefined; }, 2500);
  }

  // A modal makes its DOM siblings inert. Keep the window controls reachable
  // above it, including when a side sheet has its own transformed backdrop.
  function followModal(bar: HTMLElement) {
    const home = bar.parentElement!;
    function place() {
      const modal = Array.from(document.querySelectorAll('dialog:modal')).at(-1);
      const parent = modal ?? home;
      if (bar.parentElement === parent) return;
      if (bar.matches(':popover-open')) bar.hidePopover();
      parent.append(bar);
      bar.popover = modal ? 'manual' : null;
      if (modal) bar.showPopover();
    }
    const observer = new MutationObserver(records => {
      if (!bar.isConnected || records.some(r => r.type === 'attributes' && r.target instanceof HTMLDialogElement)) place();
    });
    observer.observe(document.body, {subtree:true, childList:true, attributes:true, attributeFilter:['open']});
    place();
    return { destroy() { observer.disconnect(); } };
  }

  onMount(() => {
    mounted = true;
    void sync();
    const listener = win.onResized(sync);
    return () => {
      mounted = false;
      clearTimeout(wheelTimer);
      delete document.documentElement.dataset.windowBar;
      void listener.then(remove => remove());
    };
  });
</script>

<svelte:window on:keydown={onKey} on:pointermove={revealAtEdge} on:wheel|passive={scrollToTop} on:blur={() => revealed = false} />
<div class="bar" use:followModal class:fullscreen class:revealed style:--caption-bg={background} style:--caption-ink={foreground} role="group" aria-label="Fenstersteuerung">
  <div class="drag" data-tauri-drag-region={!fullscreen ? '' : undefined}>
    <img src="/favicon.ico" alt="" /> Dashbohub
  </div>
  <button type="button" on:click={toggleFullscreen} title={fullscreen ? 'Vollbild verlassen (F11)' : 'Vollbild (F11)'}
    aria-label={fullscreen ? 'Vollbild verlassen' : 'Vollbild'} aria-pressed={fullscreen}>
    {#if fullscreen}<Shrink size={15} />{:else}<Expand size={15} />{/if}
  </button>
  {#if !fullscreen}
    <button type="button" on:click={() => win.minimize()} title="Minimieren" aria-label="Minimieren"><Minus size={14} /></button>
    <button type="button" on:click={() => win.toggleMaximize()} title={maximized ? 'Wiederherstellen' : 'Maximieren'} aria-label={maximized ? 'Wiederherstellen' : 'Maximieren'}>
      {#if maximized}<Copy size={12} />{:else}<Square size={12} />{/if}
    </button>
    <button type="button" class="close" on:click={() => win.close()} title="Schließen" aria-label="Fenster schließen"><X size={15} /></button>
  {/if}
</div>

<style>
  .bar { position:fixed; z-index:2147483646; inset:0 0 auto; display:flex; align-items:stretch; height:32px;
    width:100%; margin:0; border:0; padding:0; background:var(--caption-bg); color:var(--caption-ink); user-select:none; font:12px 'Segoe UI',sans-serif; }
  .drag { display:flex; align-items:center; gap:8px; padding-inline:10px; flex:1; }
  .drag img { width:16px; height:16px; pointer-events:none; }
  button { display:grid; place-items:center; width:46px; background:transparent; color:inherit; }
  button:hover { background:color-mix(in srgb,currentColor 14%,transparent); }
  .close:hover { color:white; background:#c42b1c; }
  button:focus-visible { outline:2px solid currentColor; outline-offset:-3px; }
  .fullscreen { transition:transform 150ms ease-out; }
  .fullscreen:not(.revealed):not(:has(:focus-visible)) { transform:translateY(-100%); }
  @media (prefers-reduced-motion:reduce) { .fullscreen { transition:none; } }
  @media (forced-colors:active) { .bar { background:Canvas; color:CanvasText; } }
</style>
