<script lang="ts">
  import ExpandIcon from "./ExpandIcon.svelte";
  import SideSheet from "./SideSheet.svelte";
  import SheetIcon from "./SheetIcon.svelte";
  let viewerDeleteConfirm=false;
  let viewerDeleting=false;
  import { isDesktop } from '$lib/desktop';
  import { onDestroy, onMount } from 'svelte';
  import { fade } from 'svelte/transition';
  import { fetchScribbles, createScribble, deleteScribble, pinScribble, type ScribbleDto } from '$lib/api';
  import ScribbleModal from './ScribbleModal.svelte';
  import ScribbleContent from './ScribbleContent.svelte';

  /** Compact mode reduces height when many widgets are active */
  export let compact = false;
  export let expanded = false;
  export let detailed: boolean | undefined = undefined;
  $: showDetails = detailed ?? expanded;
  export let visible = true;
  export let onToggleExpand: (() => void) | null = null;
  /** Hide the add button (e.g. in standby) */
  export let showAddButton = true;
  /** Only show latest scribble (for standby mode) */
  export let standbyMode = false;
  /** Rotation interval (seconds) for dashboard paging (reuses existing settings) */
  export let rotationSeconds: number | null = null;

  let scribbles: ScribbleDto[] = [];
  let loading = true;
  let error: string | null = null;
  let modalOpen = false;
  let viewerOpen = false;
  let viewerScribble: ScribbleDto | null = null;
  let authorName = '';

  let pageSize = 4;
  let pageIndex = 0;
  let pageRotateInterval: ReturnType<typeof setInterval> | null = null;

  const SCRIBBLES_CACHE_KEY = 'dashbo_scribbles_cache_v1';
  const SCRIBBLES_CACHE_TTL_MS = 5 * 60 * 1000;

  async function load(showLoading = true) {
    if (showLoading) loading = true;
    error = null;
    try {
      const r = await fetchScribbles();
      scribbles = r.scribbles;
      cacheScribbles(scribbles);
    } catch (e: any) {
      error = e?.message || 'Fehler beim Laden';
    } finally {
      loading = false;
    }
  }

  function loadFromCache(): boolean {
    if (isDesktop() || typeof localStorage === 'undefined') return false;
    try {
      const raw = localStorage.getItem(SCRIBBLES_CACHE_KEY);
      if (!raw) return false;
      const parsed = JSON.parse(raw) as { at?: number; scribbles?: ScribbleDto[] };
      const at = typeof parsed?.at === 'number' ? parsed.at : 0;
      const isFresh = at > 0 && Date.now() - at <= SCRIBBLES_CACHE_TTL_MS;
      if (!isFresh || !Array.isArray(parsed?.scribbles)) return false;
      scribbles = parsed.scribbles;
      return scribbles.length > 0;
    } catch {
      return false;
    }
  }

  function cacheScribbles(items: ScribbleDto[]) {
    if (isDesktop() || typeof localStorage === 'undefined') return;
    try {
      localStorage.setItem(SCRIBBLES_CACHE_KEY, JSON.stringify({ at: Date.now(), scribbles: items }));
    } catch {
      // ignore
    }
  }

  function getAuthorFromStorage(): string {
    if (isDesktop() || typeof localStorage === 'undefined') return '';
    return localStorage.getItem('dashbo_scribble_author') ?? '';
  }

  function setAuthorToStorage(name: string) {
    if (isDesktop() || typeof localStorage === 'undefined') return;
    localStorage.setItem('dashbo_scribble_author', name);
  }

  onMount(() => {
    loadFromCache();
    authorName = getAuthorFromStorage();
    void load();
    const refresh = () => { pageIndex = 0; void load(false); };
    window.addEventListener('scribbles-changed', refresh);
    return () => window.removeEventListener('scribbles-changed', refresh);
  });

  onDestroy(() => {
    if (pageRotateInterval) clearInterval(pageRotateInterval);
    pageRotateInterval = null;
  });

  function openModal() {
    modalOpen = true;
  }

  function closeModal() {
    modalOpen = false;
  }

  async function handleSave(note: { imageData: string; authorName: string }) {
    const { imageData, authorName: author } = note;
    try {
      await createScribble({ imageData, authorName: author || undefined });
      authorName = author;
      setAuthorToStorage(author);
      closeModal();
      await load(false);
    } catch (err: any) {
      throw new Error(err?.message || 'Speichern fehlgeschlagen');
    }
  }

  async function handleDelete(id: number) {
    if (viewerDeleting) return;
    viewerDeleting = true;
    try {
      await deleteScribble(id);
      scribbles = scribbles.filter((s) => s.id !== id);
      viewerOpen = false;
      viewerScribble = null;
    } catch (err: any) {
      error = err?.message || 'Löschen fehlgeschlagen';
    } finally {
      viewerDeleting=false;
    }
  }

  async function handlePin(id: number, pinned: boolean) {
    try {
      await pinScribble(id, pinned);
      await load(false);
      // Update viewer to reflect the new pinned state immediately
      if (viewerScribble && viewerScribble.id === id) {
        viewerScribble = scribbles.find((s) => s.id === id) ?? null;
      }
    } catch (err: any) {
      error = err?.message || 'Aktualisierung fehlgeschlagen';
    }
  }

  function openViewer(scribble: ScribbleDto) {
    viewerDeleteConfirm = false;
    viewerScribble = scribble;
    viewerOpen = true;
  }

  function closeViewer() {
    viewerOpen = false;
    viewerScribble = null;
  }

  function formatTime(iso: string): string {
    try {
      const d = new Date(iso);
      return d.toLocaleString('de-DE', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });
    } catch {
      return '';
    }
  }

  function clampRotationSeconds(value: unknown): number {
    const n = Math.round(Number(value));
    if (!Number.isFinite(n)) return 20;
    return Math.max(5, Math.min(300, n));
  }

  $: pageSize = compact ? 3 : 4;
  $: pageCount = Math.max(1, Math.ceil(scribbles.length / pageSize));
  $: if (pageIndex >= pageCount) pageIndex = 0;
  $: visibleScribbles = scribbles.slice(pageIndex * pageSize, pageIndex * pageSize + pageSize);

  function scheduleRotation(enabled: boolean, count: number, seconds: number) {
    if (pageRotateInterval) clearInterval(pageRotateInterval);
    pageRotateInterval = null;
    if (enabled && count > 1) {
      pageRotateInterval = setInterval(() => {
        pageIndex = (pageIndex + 1) % count;
      }, seconds * 1000);
    }
  }

  $: scheduleRotation(!standbyMode && visible && !showDetails, pageCount, clampRotationSeconds(rotationSeconds));
</script>

{#if standbyMode}
  <!-- Standby: Show recent scribbles -->
  {#if scribbles.length > 0}
    <div class="scribble-standby" transition:fade={{ duration: 300 }}>
      <div class="flex items-center gap-2 mb-3">
        <svg class="w-4 h-4 text-white/60" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15.232 5.232l3.536 3.536m-2.036-5.036a2.5 2.5 0 113.536 3.536L6.5 21.036H3v-3.572L16.732 3.732z" />
        </svg>
        <span class="text-sm font-medium text-white/70">Notizen</span>
      </div>
      <div class="grid grid-cols-2 gap-3">
        {#each scribbles.slice(0, 4) as scribble (scribble.id)}
          <div class="bg-white/5 rounded-xl p-2 backdrop-blur-sm inline-flex flex-col items-center">
            <ScribbleContent note={scribble} size="w-32 aspect-square rounded-lg" />
            {#if scribble.authorName}
              <div class="text-white/50 text-xs mt-1.5 truncate">
                {scribble.authorName}
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  {/if}
{:else}
  <!-- Dashboard Widget -->
  <div class="scribble-widget rounded-lg bg-white/5 p-3 text-white {compact ? 'pb-2' : ''}" class:expanded={showDetails}>
    <!-- Header -->
    <div class="flex items-center justify-between mb-2">
      <div class="flex items-center gap-2">
        <svg class="w-4 h-4 text-white/60" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15.232 5.232l3.536 3.536m-2.036-5.036a2.5 2.5 0 113.536 3.536L6.5 21.036H3v-3.572L16.732 3.732z" />
        </svg>
        <span class="text-sm font-medium text-white/80">Notizen</span>
        {#if scribbles.length > 0}
          <span class="text-xs text-white/40">({scribbles.length})</span>
        {/if}
      </div>
      <div class="flex items-center gap-1">
        {#if onToggleExpand}
          <button
            type="button"
            class="p-1 rounded text-white/60 hover:text-white hover:bg-white/10 transition-colors"
            on:click|stopPropagation={onToggleExpand}
            aria-expanded={expanded} aria-label={expanded ? 'Notizen verkleinern' : 'Notizen vergrößern'}
          title={expanded ? 'Verkleinern' : 'Vergrößern'}
          >
            <ExpandIcon {expanded} />
          </button>
        {/if}
        {#if showAddButton}
          <button
            type="button"
            class="p-1 rounded text-white/60 hover:text-white hover:bg-white/10 transition-colors"
            on:click|stopPropagation={openModal}
            title="Neue Notiz"
          >
            <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
            </svg>
          </button>
        {/if}
      </div>
    </div>

    <div data-widget-scroll class:scrollable={showDetails} class:hover-scroll={showDetails}>
    {#if loading && scribbles.length === 0}
      <div class="text-white/40 text-sm py-4 text-center">Laden...</div>
    {:else if error && scribbles.length === 0}
      <div class="text-rose-400/80 text-sm py-2">{error}</div>
    {:else if scribbles.length === 0}
      <button
        type="button"
        class="w-full py-6 text-center text-white/40 hover:text-white/60 hover:bg-white/5 rounded-lg transition border border-dashed border-white/10"
        on:click={openModal}
      >
        <svg class="w-8 h-8 mx-auto mb-2 opacity-50" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M15.232 5.232l3.536 3.536m-2.036-5.036a2.5 2.5 0 113.536 3.536L6.5 21.036H3v-3.572L16.732 3.732z" />
        </svg>
        <span class="text-sm">Erste Notiz erstellen</span>
      </button>
    {:else}
      <!-- Grid (up to 4 notes at once; rotates when more exist) -->
      <div class={`grid gap-2 ${compact ? 'grid-cols-3' : 'grid-cols-2 xl:grid-cols-3'}`}>
        {#each showDetails ? scribbles : visibleScribbles as scribble (scribble.id)}
          <button
            type="button"
            class="rounded-xl overflow-hidden bg-white/5 hover:bg-white/10 transition text-left"
            on:click={() => openViewer(scribble)}
          >
            <div class="p-2">
              <ScribbleContent note={scribble} size="w-full aspect-[4/3] rounded-lg" />
              {#if scribble.authorName}
                <div class="mt-1 text-xs text-white/55 truncate">{scribble.authorName}</div>
              {/if}
            </div>
          </button>
        {/each}
      </div>
    {/if}
    </div>
  </div>
{/if}

<!-- Create Modal -->
<ScribbleModal bind:open={modalOpen} {authorName} on:close={closeModal} onSave={handleSave} />

{#if viewerOpen && viewerScribble}
  <SideSheet title={viewerDeleteConfirm ? 'Notiz löschen?' : 'Notiz'} icon={viewerDeleteConfirm ? 'trash' : 'note'}
    onClose={() => viewerDeleteConfirm ? viewerDeleteConfirm = false : closeViewer()}
    primaryLabel={viewerDeleteConfirm ? 'Löschen' : ''} danger={viewerDeleteConfirm} busy={viewerDeleting}
    onPrimary={() => viewerScribble && handleDelete(viewerScribble.id)}>
    <svelte:fragment slot="headerActions">
      {#if !viewerDeleteConfirm}
        <button class="sheet-icon-button" type="button" title="Notiz löschen" aria-label="Notiz löschen" on:click={() => viewerDeleteConfirm = true}><SheetIcon name="trash" size={17} /></button>
      {/if}
    </svelte:fragment>
    <ScribbleContent note={viewerScribble} size="w-full rounded-control bg-white" full />
    <p class="mt-4 text-sm text-white/65">{viewerScribble.authorName ? viewerScribble.authorName + ' · ' : ''}{formatTime(viewerScribble.createdAt)}</p>
    {#if !viewerDeleteConfirm}<button type="button" class="mt-4 rounded-lg border border-white/15 px-3 py-2 text-sm" aria-pressed={viewerScribble.pinned}
      on:click={() => viewerScribble && handlePin(viewerScribble.id,!viewerScribble.pinned)}>{viewerScribble.pinned ? 'Anheftung lösen' : 'Notiz anheften'}</button>{/if}
    {#if error}<p role="alert" class="mt-2 text-sm text-rose-300">{error}</p>{/if}
  </SideSheet>
{/if}

<style>
  .scribble-widget.expanded { display:flex; flex:1; flex-direction:column; min-height:0; }
  .scrollable { min-height:0; overflow:auto; }
</style>
