<script lang="ts">
  import { onMount } from 'svelte';
  import { fade } from 'svelte/transition';
  import Minimize2 from '@lucide/svelte/icons/minimize-2';
  import Newspaper from '@lucide/svelte/icons/newspaper';
  import ArrowRight from '@lucide/svelte/icons/arrow-right';
  import { fetchNews, type NewsItemDto, type NewsResponseDto } from '$lib/api';

  export let variant: 'panel' | 'plain' = 'panel';
  export let expanded = false;
  export let compact = false;
  export let tone: 'light' | 'dark' = 'light';
  export let linkTarget: import('$lib/api').NewsLinkTarget = 'same';
  export let onToggleExpand: (() => void) | null = null;

  import { isDesktop } from '$lib/desktop';
  let staleAt: string | null = null;
  let items: NewsItemDto[] = [];
  let loading = true;
  let source: NewsResponseDto['source'] = 'zeit';
  let page = 0;
  let pageTimer: ReturnType<typeof setInterval> | null = null;
  let transitioning = false;

  const PAGE_SIZE = 3;
  const PAGE_SIZE_TALL = 5;
  const MAX_ITEMS = 12;
  const PAGE_ROTATE_MS = 20_000;
  const TRANSITION_OUT_MS = 180;
  const TRANSITION_IN_MS = 220;

  let isTallScreen = false;

  const NEWS_CACHE_KEY = 'dashbo_news_cache_v1';
  const NEWS_CACHE_TTL_MS = 5 * 60 * 1000;

  function loadFromCache(): boolean {
    if (isDesktop() || typeof localStorage === 'undefined') return false;
    try {
      const raw = localStorage.getItem(NEWS_CACHE_KEY);
      if (!raw) return false;
      const parsed = JSON.parse(raw) as { at?: number; items?: NewsItemDto[]; source?: NewsResponseDto['source'] };
      const at = typeof parsed?.at === 'number' ? parsed.at : 0;
      const isFresh = at > 0 && Date.now() - at <= NEWS_CACHE_TTL_MS;
      if (!isFresh || !Array.isArray(parsed?.items)) return false;
      items = parsed.items;
      if (typeof parsed?.source === 'string') source = parsed.source as any;
      startPageRotation();
      loading = false;
      return true;
    } catch {
      return false;
    }
  }

  async function load(showLoading = true) {
    if (showLoading) loading = true;
    try {
      const r = await fetchNews();
      staleAt = r.stale ? (r.fetchedAt ?? null) : null;
      source = r.source;
      items = (r.items ?? []).slice(0, MAX_ITEMS);
      startPageRotation();

      if (!isDesktop() && typeof localStorage !== 'undefined') {
        try {
          localStorage.setItem(NEWS_CACHE_KEY, JSON.stringify({ at: Date.now(), source, items }));
        } catch {
          // ignore
        }
      }
    } catch {
      // fail closed: hide items
      items = [];
      stopPageRotation();
    } finally {
      loading = false;
    }
  }

  function stopPageRotation() {
    if (pageTimer) {
      clearInterval(pageTimer);
      pageTimer = null;
    }
  }

  function startPageRotation() {
    stopPageRotation();
    const pageCount = Math.ceil(Math.min(items.length, MAX_ITEMS) / PAGE_SIZE);
    if (pageCount <= 1) {
      page = 0;
      return;
    }
    if (page >= pageCount) page = 0;
    pageTimer = setInterval(() => {
      const nextCount = Math.ceil(Math.min(items.length, MAX_ITEMS) / PAGE_SIZE);
      if (nextCount <= 1) {
        page = 0;
        stopPageRotation();
        return;
      }
      transitioning = true;
      setTimeout(() => {
        page = (page + 1) % nextCount;
        setTimeout(() => {
          transitioning = false;
        }, TRANSITION_IN_MS + 50);
      }, TRANSITION_OUT_MS);
    }, PAGE_ROTATE_MS);
  }

  const SOURCE_LABEL: Record<string, string> = {
    zeit: 'ZEIT',
    guardian: 'Guardian',
    newyorker: 'New Yorker',
    sz: 'SZ'
  };

  function itemSourceLabel(it: NewsItemDto): string {
    const s = (it as any)?.source;
    return typeof s === 'string' && SOURCE_LABEL[s] ? SOURCE_LABEL[s] : '';
  }

  // Feed titles usually read "Kicker: Headline" – show the kicker bold and the rest below it.
  function splitHeadline(it: NewsItemDto): { head: string; sub: string } {
    const title = it.title.trim();
    const at = title.indexOf(': ');
    if (at > 0 && at <= 60) return { head: title.slice(0, at), sub: title.slice(at + 2) };
    return { head: title, sub: it.teaser?.trim() ?? '' };
  }

  $: containerClass = variant === 'plain'
    ? tone === 'dark'
      ? 'text-zinc-900'
      : 'text-white'
    : tone === 'dark'
      ? 'rounded-lg backdrop-blur-md bg-white/58 border border-black/12 p-3 text-zinc-900'
      : 'rounded-lg backdrop-blur-md bg-black/34 border border-white/5 p-3 text-white';
  $: effectivePageSize = expanded ? 12 : compact ? 2 : isTallScreen ? PAGE_SIZE_TALL : PAGE_SIZE;

  onMount(() => {
    loadFromCache();
    void load(false);
    const t = setInterval(() => void load(false), 10 * 60 * 1000);

    // Detect tall screens for larger page size
    const mql = window.matchMedia('(min-height: 1300px)');
    isTallScreen = mql.matches;
    const onHeightChange = (e: MediaQueryListEvent) => { isTallScreen = e.matches; };
    mql.addEventListener('change', onHeightChange);

    return () => {
      clearInterval(t);
      stopPageRotation();
      mql.removeEventListener('change', onHeightChange);
    };
  });
</script>

<style>
  .news-height {
    height: 10rem;
  }
  .news-height--compact {
    height: 6rem;
  }
  .news-head {display:flex;align-items:center;justify-content:space-between;gap:8px;min-height:52px;}
  .news-head h3 {display:flex;align-items:center;gap:10px;margin:0;font-size:1rem;font-weight:600;}
  .stale {font-size:.75rem;opacity:.6;}
  .show-all {display:inline-flex;align-items:center;gap:6px;min-height:40px;padding:0 8px;margin-right:-8px;border-radius:10px;font-size:.8rem;opacity:.7;transition:opacity 120ms,background-color 120ms;}
  .show-all:hover {opacity:1;background:rgb(255 255 255 / 10%);}
  .news-list {display:flex;flex-direction:column;}
  .news-item {display:block;padding:9px 0;border-top:1px solid rgb(255 255 255 / 9%);}
  .news-item strong {display:block;font-size:.92rem;font-weight:600;line-height:1.3;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;}
  .news-item span:not(.source) {display:-webkit-box;-webkit-line-clamp:2;line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;margin-top:2px;font-size:.84rem;line-height:1.35;opacity:.68;}
  .news-item:hover strong {text-decoration:underline;text-underline-offset:2px;}
  .source {margin-right:6px;font-size:.62rem;letter-spacing:.12em;text-transform:uppercase;opacity:.55;}
  .dark .news-item {border-color:rgb(0 0 0 / 10%);}
  .dark .show-all:hover {background:rgb(0 0 0 / 8%);}
  @media (min-height: 1300px) {
    .news-height:not(.news-height--compact) {
      height: 16rem;
    }
    .news-height--compact {
      height: 8rem;
    }
  }
</style>

{#if loading || items.length > 0}
  <div class="news {containerClass} {expanded ? 'flex-1 flex flex-col' : ''}" class:dark={tone === 'dark'}>
    <div class="news-head">
      <h3><Newspaper size={19} aria-hidden="true" /> News</h3>
      <div class="flex items-center gap-2">
        {#if staleAt}<span class="stale">Stand {new Date(staleAt).toLocaleString('de-DE')}</span>{/if}
        {#if onToggleExpand}
          <button
            type="button"
            class={expanded ? 'widget-icon-button' : 'show-all'}
            on:click|stopPropagation={onToggleExpand}
            aria-expanded={expanded} aria-label={expanded ? 'News verkleinern' : 'News vergrößern'}
            title={expanded ? 'Verkleinern' : 'Alle anzeigen'}
          >
            {#if expanded}<Minimize2 size={18}/>{:else}Alle anzeigen <ArrowRight size={14} />{/if}
          </button>
        {/if}
      </div>
    </div>

    {#if items.length > 0}
      {@const maxItems = compact ? 6 : MAX_ITEMS}
      {@const pageSize = compact ? 2 : (isTallScreen ? PAGE_SIZE_TALL : PAGE_SIZE)}
      {@const displayItems = expanded ? items : items.slice(0, maxItems)}
      {@const start = expanded ? 0 : page * pageSize}
      {@const view = expanded ? displayItems : items.slice(start, start + pageSize)}
      <div
        data-widget-scroll class="relative {expanded ? 'flex-1 overflow-y-auto hover-scroll' : 'overflow-hidden news-height'}"
        class:news-height--compact={compact && !expanded}
      >
        {#key expanded ? 'expanded' : page}
          <div
            class="news-list {transitioning && !expanded ? 'absolute inset-x-0 top-0' : ''}"
            in:fade={{ duration: TRANSITION_IN_MS, delay: expanded ? 0 : TRANSITION_OUT_MS }}
            out:fade={{ duration: TRANSITION_OUT_MS }}
          >
            {#each view as it (it.url)}
              {@const parts = splitHeadline(it)}
              <a
                class="news-item"
                href={it.url}
                target={linkTarget === 'external' ? '_blank' : undefined}
                rel={linkTarget === 'external' ? 'noopener noreferrer' : undefined}
              >
                <strong>
                  {#if source === 'mixed'}
                    {@const lbl = itemSourceLabel(it)}
                    {#if lbl}<span class="source">{lbl}</span>{/if}
                  {/if}
                  {parts.head}
                </strong>
                {#if parts.sub}<span>{parts.sub}</span>{/if}
              </a>
            {/each}
          </div>
        {/key}
      </div>
    {:else}
      <div class={`text-sm ${tone === 'dark' ? 'text-zinc-700/75' : 'text-white/50'}`}>Keine Artikel verfügbar.</div>
    {/if}
  </div>
{/if}
