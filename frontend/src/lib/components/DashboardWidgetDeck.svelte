<script lang="ts">
  import { onDestroy, tick } from 'svelte';

  type Widget = 'todo' | 'news' | 'scribble';
  export let available: Record<Widget, boolean>;
  let deck: HTMLDivElement;
  let expanded: Widget | null = null;
  let content: Widget | null = null;
  let frame = 0;
  let revision = 0;
  let overviewScroll = 0;
  const detailScroll = new Map<string, number>();

  function geometry(widgets: HTMLElement[]) {
    return widgets.map(el => ({
      height: el.getBoundingClientRect().height,
      opacity: Number(getComputedStyle(el).opacity)
    }));
  }

  function clearMotion(widgets: HTMLElement[]) {
    for (const el of widgets) {
      el.style.removeProperty('height');
      el.style.removeProperty('opacity');
    }
  }

  function scrollArea(widget: Widget) {
    return deck.querySelector<HTMLElement>(`[data-dashboard-widget="${widget}"] [data-widget-scroll]`);
  }

  async function toggle(widget: Widget) {
    const currentRevision = ++revision;
    const widgets = Array.from(deck.querySelectorAll<HTMLElement>('[data-dashboard-widget]'));
    const from = geometry(widgets);
    const startScroll = deck.scrollTop;
    const previous = expanded;
    const next = expanded === widget ? null : widget;
    if (expanded) detailScroll.set(expanded, scrollArea(expanded)?.scrollTop ?? 0);
    else if (!frame) overviewScroll = startScroll;

    cancelAnimationFrame(frame);
    frame = 0;
    clearMotion(widgets);
    expanded = next;
    content = next;
    await tick();
    if (revision !== currentRevision) return;

    const to = geometry(widgets);
    const endScroll = next ? 0 : Math.min(overviewScroll, Math.max(0,deck.scrollHeight - deck.clientHeight));
    if (next) {
      const area = scrollArea(next);
      if (area) area.scrollTop = detailScroll.get(next) ?? 0;
    }
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
      deck.scrollTop = endScroll;
      return;
    }

    const closing = !next && previous;
    if (closing) {
      // Keep the detail rows visible while the card contracts around them.
      content = closing;
      await tick();
      if (revision !== currentRevision) return;
    }
    const closingArea = closing ? scrollArea(closing) : null;
    const closingScroll = closing ? detailScroll.get(closing) ?? 0 : 0;

    // Both endpoints are measured in the real layout. Retoggling starts at the currently painted size.
    function draw(progress: number) {
      for (let i = 0; i < widgets.length; i++) {
        const a = from[i]!;
        const b = to[i]!;
        widgets[i]!.style.height = `${a.height + (b.height - a.height) * progress}px`;
        widgets[i]!.style.opacity = String(a.opacity + (b.opacity - a.opacity) * progress);
      }
      if (closingArea) closingArea.scrollTop = closingScroll * (1 - progress);
      deck.scrollTop = startScroll + (endScroll - startScroll) * progress;
    }

    draw(0);
    let previousFrame = performance.now();
    let elapsed = 0;
    function step(time: number) {
      // A stalled WebView should resume the motion rather than skip to its end.
      elapsed += Math.min(32, Math.max(0, time - previousFrame));
      previousFrame = time;
      const t = Math.min(1, elapsed / 280);
      if (t < 1) {
        draw(t*t*(3 - 2*t));
        frame = requestAnimationFrame(step);
      } else {
        frame = 0;
        content = next;
        void tick().then(() => {
          if (revision !== currentRevision) return;
          clearMotion(widgets);
          deck.scrollTop = endScroll;
        });
      }
    }
    frame = requestAnimationFrame(step);
  }

  $: if (expanded && !available[expanded]) void toggle(expanded);

  onDestroy(() => {
    revision++;
    if (frame) cancelAnimationFrame(frame);
  });
</script>

<div class="widget-deck hover-scroll" bind:this={deck}>
  <slot {expanded} {content} {toggle} />
</div>

<style>
  .widget-deck {
    flex: 1;
    min-height: 0;
    overflow: auto;
    overflow-anchor: none;
    overscroll-behavior: contain;
  }
  .widget-deck :global([data-dashboard-widget]) { overflow: clip; }
  .widget-deck :global([data-dashboard-widget][inert]) { height: 0; opacity: 0; }
  .widget-deck :global([data-dashboard-widget].full) { height: 100%; }
  .widget-deck :global(.widget-surface) { display: flex; flex-direction: column; min-height: 0; }
  .widget-deck :global(.showing > .widget-surface) { height: 100%; }
</style>
