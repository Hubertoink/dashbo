<script lang="ts">
  import { onDestroy, onMount } from 'svelte';

  export let root: HTMLElement | null = null;

  type Entry = { id: string; label: string; children: { id: string; label: string }[] };

  let entries: Entry[] = [];
  let active = '';
  let activeChild = '';
  let navEl: HTMLElement;
  let marker = { top: 0, height: 0, visible: false };
  let lockUntil = 0;
  let frame = 0;
  let observer: MutationObserver | null = null;
  let rebuildTimer: ReturnType<typeof setTimeout> | null = null;

  const slug = (text: string) => 'settings-' + text.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
  const reducedMotion = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  function headingOf(section: HTMLElement) {
    return section.querySelector<HTMLElement>(':scope > h2, :scope > div > h2, :scope > header h2');
  }

  function collect() {
    if (!root) return;
    const sections = [...root.querySelectorAll<HTMLElement>('section')]
      .filter((s) => !s.parentElement?.closest('section') && headingOf(s));
    const next = sections.map((section) => {
      const label = headingOf(section)!.textContent!.trim();
      if (!section.id) section.id = slug(label);
      const groupSelector = '[role="region"][aria-label], .rounded-xl.bg-white\\/5, .rounded-xl.border.border-white\\/10, .wake-card';
      const groups = [...section.querySelectorAll<HTMLElement>(groupSelector)]
        .filter((g) => !g.parentElement?.closest(groupSelector) && g.offsetParent !== null);
      const children = groups.map((group) => {
        const title = group.getAttribute('aria-label')
          ?? group.querySelector<HTMLElement>('h3, strong, .font-medium')?.textContent ?? '';
        const childLabel = title.split('\n')[0].trim().slice(0, 40);
        if (!childLabel) return null;
        if (!group.id) group.id = slug(label + '-' + childLabel);
        return { id: group.id, label: childLabel };
      }).filter((c): c is { id: string; label: string } => c !== null);
      return { id: section.id, label, children: children.length > 1 ? children : [] };
    });
    if (JSON.stringify(next) !== JSON.stringify(entries)) {
      entries = next;
      requestAnimationFrame(updateActive);
    }
  }

  function headerBottom() {
    const header = root?.querySelector<HTMLElement>(':scope > header');
    return header ? Math.max(0, header.getBoundingClientRect().bottom) : 0;
  }

  function headerOffset() {
    const bar = navEl && getComputedStyle(navEl).position === 'sticky' ? navEl.offsetHeight : 0;
    return headerBottom() + bar + 24;
  }

  function updateActive() {
    frame = 0;
    if (Date.now() < lockUntil || !entries.length) return;
    const line = headerOffset() + 40;
    const atBottom = window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 4;
    let current = entries[0];
    for (const entry of entries) {
      const el = document.getElementById(entry.id);
      if (el && el.getBoundingClientRect().top <= line) current = entry;
    }
    if (atBottom) current = entries[entries.length - 1];
    let child = '';
    for (const c of current.children) {
      const el = document.getElementById(c.id);
      if (el && el.getBoundingClientRect().top <= line) child = c.id;
    }
    setActive(current.id, child);
  }

  function setActive(id: string, child: string) {
    if (id === active && child === activeChild) return;
    active = id;
    activeChild = child;
    requestAnimationFrame(placeMarker);
  }

  function placeMarker() {
    const link = navEl?.querySelector<HTMLElement>(`[data-target="${activeChild || active}"]`);
    if (!link) { marker = { ...marker, visible: false }; return; }
    marker = { top: link.offsetTop, height: link.offsetHeight, visible: true };
    if (getComputedStyle(navEl).position === 'sticky') {
      link.scrollIntoView({ inline: 'center', block: 'nearest', behavior: reducedMotion() ? 'auto' : 'smooth' });
    }
  }

  const ease = (t: number) => (t < .5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);

  function jump(id: string, parent: string) {
    const target = document.getElementById(id);
    if (!target) return;
    setActive(parent, parent === id ? '' : id);
    const from = window.scrollY;
    const to = Math.max(0, Math.min(
      from + target.getBoundingClientRect().top - headerOffset(),
      document.documentElement.scrollHeight - window.innerHeight
    ));
    const duration = reducedMotion() ? 0 : Math.min(900, 380 + Math.abs(to - from) * .25);
    lockUntil = Date.now() + duration + 80;
    const start = performance.now();
    const step = (now: number) => {
      const t = duration ? Math.min(1, (now - start) / duration) : 1;
      window.scrollTo(0, from + (to - from) * ease(t));
      if (t < 1) requestAnimationFrame(step);
      else highlight(target);
    };
    requestAnimationFrame(step);
  }

  function highlight(target: HTMLElement) {
    const heading = target.matches('section')
      ? headingOf(target)
      : target.querySelector<HTMLElement>('h3, strong, .font-medium') ?? target;
    if (!heading || reducedMotion()) return;
    heading.classList.remove('settings-nav-arrived');
    void heading.offsetWidth;
    heading.classList.add('settings-nav-arrived');
    setTimeout(() => heading.classList.remove('settings-nav-arrived'), 1200);
  }

  function onScroll() {
    if (!frame) frame = requestAnimationFrame(updateActive);
  }

  function measureHeader() {
    if (root) root.style.setProperty('--settings-head', `${Math.round(headerBottom())}px`);
  }

  function onResize() {
    measureHeader();
    onScroll();
    requestAnimationFrame(placeMarker);
  }

  let mounted = false;
  let observed: HTMLElement | null = null;

  function start(el: HTMLElement) {
    observer?.disconnect();
    observed = el;
    measureHeader();
    collect();
    observer = new MutationObserver(() => {
      if (rebuildTimer) clearTimeout(rebuildTimer);
      rebuildTimer = setTimeout(collect, 150);
    });
    observer.observe(el, { childList: true, subtree: true });
  }

  $: if (mounted && root && root !== observed) start(root);

  onMount(() => {
    mounted = true;
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onResize);
  });

  onDestroy(() => {
    observer?.disconnect();
    if (rebuildTimer) clearTimeout(rebuildTimer);
    if (typeof window !== 'undefined') {
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onResize);
      if (frame) cancelAnimationFrame(frame);
    }
  });
</script>

{#if entries.length > 1}
  <nav class="settings-nav" bind:this={navEl} aria-label="Einstellungen-Abschnitte">
    <span class="marker" class:visible={marker.visible} style:transform="translateY({marker.top}px)" style:height="{marker.height}px" aria-hidden="true"></span>
    <ul>
      {#each entries as entry (entry.id)}
        <li>
          <a href="#{entry.id}" data-target={entry.id} class:active={active === entry.id}
            aria-current={active === entry.id && !activeChild ? 'location' : undefined}
            on:click|preventDefault={() => jump(entry.id, entry.id)}>{entry.label}</a>
          {#if entry.children.length}
            <ul class="children" class:open={active === entry.id}>
              {#each entry.children as child (child.id)}
                <li>
                  <a href="#{child.id}" data-target={child.id} class:active={activeChild === child.id}
                    aria-current={activeChild === child.id ? 'location' : undefined}
                    on:click|preventDefault={() => jump(child.id, entry.id)}>{child.label}</a>
                </li>
              {/each}
            </ul>
          {/if}
        </li>
      {/each}
    </ul>
  </nav>
{/if}

<style>
  .settings-nav {
    position: fixed; z-index: 20;
    top: var(--settings-head, 112px);
    left: max(24px, calc(50% - 360px - 260px)); width: 200px;
    max-height: calc(100vh - var(--settings-head, 112px) - 24px); overflow-y: auto; scrollbar-width: none;
    padding: 6px 0 6px 18px;
  }
  .settings-nav::-webkit-scrollbar { display: none; }
  .settings-nav::before { content: ''; position: absolute; left: 0; top: 6px; bottom: 6px; width: 1px; background: rgba(255, 255, 255, .1); }
  .marker {
    position: absolute; left: 0; top: 0; width: 2px; border-radius: 2px; background: #fff; opacity: 0;
    transition: transform .45s cubic-bezier(.2, .8, .2, 1), height .45s cubic-bezier(.2, .8, .2, 1), opacity .3s;
  }
  .marker.visible { opacity: 1; }
  ul { list-style: none; margin: 0; padding: 0; }
  a {
    display: block; padding: 7px 0; color: rgba(255, 255, 255, .45); font-size: 14px; font-weight: 400;
    line-height: 1.3; text-decoration: none; transition: color .25s;
  }
  a:hover, a:focus-visible { color: rgba(255, 255, 255, .85); outline: none; }
  a.active { color: #fff; }
  .children { display: block; max-height: 0; overflow: hidden; transition: max-height .45s cubic-bezier(.2, .8, .2, 1); }
  .children.open { max-height: 600px; }
  .children a { padding: 5px 0 5px 12px; font-size: 13px; color: rgba(255, 255, 255, .35); }
  .children a:hover { color: rgba(255, 255, 255, .8); }
  .children a.active { color: #fff; }

  @media (max-width: 1239px) {
    .settings-nav { left: 24px; width: 180px; }
  }
  @media (max-width: 899px) {
    .settings-nav {
      position: sticky; top: var(--settings-head, 88px); left: auto; width: auto; max-height: none;
      display: block; overflow-x: auto; overflow-y: hidden; padding: 0 18px;
      background: rgba(10, 10, 10, .88); backdrop-filter: blur(20px);
      border-bottom: 1px solid rgba(255, 255, 255, .1);
    }
    .settings-nav::before, .marker, .children { display: none; }
    .settings-nav > ul { display: flex; gap: 22px; white-space: nowrap; }
    a { padding: 12px 0; font-size: 13px; border-bottom: 1px solid transparent; transition: color .25s, border-color .25s; }
    a.active { border-bottom-color: #fff; }
  }
  @media (prefers-reduced-motion: reduce) {
    .marker, .children, a { transition: none; }
  }
</style>
