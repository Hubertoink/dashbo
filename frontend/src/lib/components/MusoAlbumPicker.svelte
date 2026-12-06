<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import Search from '@lucide/svelte/icons/search';
  import X from '@lucide/svelte/icons/x';
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import ArrowLeftRight from '@lucide/svelte/icons/arrow-left-right';
  import ExpandIcon from './ExpandIcon.svelte';
  import { get } from 'svelte/store';
  import { musoPlayback, playMusic, transport } from '$lib/stores/muso';

  import { MusoCoverMotion } from '$lib/musoCoverMotion';

  export let getLauncher: () => HTMLElement | undefined;
  export let onClose: () => void;

  type Album = { albumId: string; album: string; artist: string; coverFile: string | null; genre: string | null; firstSeen: number };
  type Catalog = { albums: Album[]; genres: string[] };
  const collator = new Intl.Collator('de', { numeric: true, sensitivity: 'base' });
  const cutoff = Date.now() / 1000 - 28 * 86400;
  let catalog: Catalog = { albums: [], genres: [] };
  let mode: 'Genre' | 'Alben' = 'Genre';
  let recent = false;
  let search = '';
  let searching = false;
  let position = 0;
  let preferredId = '';
  let closing = false;
  let panel: HTMLDivElement;
  let flight: HTMLDivElement;
  let panelAnimation: Animation | undefined;
  let coverAnimation: Animation | undefined;
  let motionPreference: MediaQueryList;
  const reduced = () => motionPreference?.matches ?? false;
  const motion = new MusoCoverMotion(value => position = value, reduced);
  const wrap = (i: number, count: number) => ((i % count) + count) % count;
  let loading = true;
  let busy = false;
  let error = '';
  let dialog: HTMLDialogElement;
  let searchInput: HTMLInputElement;
  let searchButton: HTMLButtonElement;
  let indexBar: HTMLDivElement;
  let stage: HTMLDivElement;

  function group(album: Album, sort: typeof mode) {
    if (sort === 'Genre') return album.genre || 'Unsortiert';
    const initial = album.album.trim().normalize('NFKD').toUpperCase().charAt(0);
    return /^[A-Z]$/.test(initial) ? initial : '#';
  }

  function order(library: Catalog, sort: typeof mode, query: string, newOnly: boolean) {
    const term = query.trim().toLowerCase();
    const ranks = new Map(library.genres.map((name, i) => [name, i]));
    const rank = (name: string) => name === 'Unsortiert' ? Infinity : ranks.get(name) ?? library.genres.length;
    return library.albums.filter(a => (!newOnly || a.firstSeen > cutoff)
      && (a.album.toLowerCase().includes(term) || a.artist.toLowerCase().includes(term))).sort((a, b) => {
        if (newOnly) return b.firstSeen - a.firstSeen || collator.compare(a.album, b.album);
        const left = group(a, sort), right = group(b, sort);
        return (sort === 'Genre' ? rank(left) - rank(right) : 0)
          || collator.compare(left, right) || collator.compare(a.album, b.album) || collator.compare(a.artist, b.artist);
      });
  }

  $: albums = order(catalog, mode, search, recent);
  $: resetOrder(albums);
  $: center = Math.round(position);
  $: index = albums.length ? wrap(center, albums.length) : 0;
  $: current = albums[index];
  $: marks = [...new Set(albums.map(a => group(a, mode)))];
  $: currentMark = current && group(current, mode);
  $: sleeves = visibleSleeves(albums, center);
  $: if (indexBar && currentMark && !searching && !recent) revealMark(indexBar, currentMark);

  async function revealMark(bar: HTMLDivElement, mark: string) {
    await tick();
    const button = Array.from(bar.children).find(el => el.textContent?.trim() === mark);
    button?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }

  function resetOrder(records: Album[]) {
    releasePointer();
    motion.stop();
    motion.place(Math.max(0, records.findIndex(a => a.albumId === preferredId)));
    preferredId = '';
  }

  function visibleSleeves(records: Album[], middle: number) {
    const count = Math.min(13, records.length);
    return Array.from({ length: count }, (_, i) => {
      const slot = middle + i - Math.floor((count - 1) / 2);
      return { record: records[wrap(slot, records.length)], slot };
    });
  }

  function pose(distance: number) {
    const depth = Math.abs(distance), tilt = Math.min(depth, 1), side = Math.sign(distance);
    const stack = Math.max(0, depth - 1);
    const x = side * (.66 * tilt + .17 * stack) * 100;
    const z = -.6 * tilt - .05 * stack;
    return `translate3d(${x}%,0,calc(var(--size) * ${z})) rotateY(${-side * tilt * 64}deg)`;
  }

  function go(slot: number) {
    motion.stop();
    // An index jump should not decode a whole library of intermediate covers.
    if (Math.abs(slot - position) > 6) motion.place(slot - Math.sign(slot - position) * 2);
    motion.glide(slot);
  }

  function step(direction: number) {
    if (!busy && !closing && albums.length > 1) go(Math.round(motion.target) + direction);
  }

  function changeMode() {
    preferredId = current?.albumId ?? '';
    recent = false;
    mode = mode === 'Genre' ? 'Alben' : 'Genre';
  }

  function jump(mark: string) {
    const i = albums.findIndex(a => group(a, mode) === mark);
    if (i !== -1) go(center + i - index);
  }

  async function toggleSearch() {
    searching = !searching;
    search = '';
    if (searching) recent = false;
    await tick();
    (searching ? searchInput : searchButton)?.focus();
  }

  function keys(event: KeyboardEvent) {
    if (event.key === 'Escape' && searching) {
      event.preventDefault();
      void toggleSearch();
    } else if (event.target !== searchInput && ['ArrowLeft', 'ArrowRight'].includes(event.key)) {
      event.preventDefault();
      step(event.key === 'ArrowLeft' ? -1 : 1);
      stage?.focus({ preventScroll: true });
    } else if (event.key === 'Enter' && event.target === stage && current) {
      event.preventDefault();
      void select(current.albumId);
    }
  }

  type Sample = { x: number; t: number };
  let drag: { id: number; origin: Sample; y: number; start: number; spacing: number; moved: boolean;
    caught: boolean; slot: number | undefined; samples: Sample[]; extreme: Sample; direction: number } | null = null;

  function pointerDown(event: PointerEvent) {
    if (busy || closing || drag || !event.isPrimary || event.button !== 0) return;
    const sleeve = (event.target as Element).closest<HTMLElement>('.sleeve');
    const width = (sleeve || stage.querySelector<HTMLElement>('.sleeve'))?.offsetWidth;
    if (!width) return;
    const origin = { x: event.clientX, t: event.timeStamp };
    drag = { id: event.pointerId, origin, y: event.clientY, start: position, spacing: width * .66, extreme: origin, direction: 0,
      moved: false, caught: Math.abs(motion.target - position) > .025,
      slot: sleeve ? Number(sleeve.dataset.slot) : undefined, samples: [origin] };
    motion.stop();
    stage.setPointerCapture(event.pointerId);
  }

  function pointerMove(event: PointerEvent) {
    if (!drag || drag.id !== event.pointerId) return;
    const dx = event.clientX - drag.origin.x;
    if (!drag.moved && (Math.abs(dx) <= 6 || Math.abs(dx) < Math.abs(event.clientY - drag.y))) return;
    drag.moved = true;
    if (albums.length < 2) return;
    const samples = drag.samples;
    const turn = drag.extreme.x - event.clientX;
    if (turn && (turn * drag.direction >= 0 || Math.abs(turn) >= 10)) {
      if (turn * drag.direction < 0) samples.splice(0, samples.length, drag.extreme);
      drag.direction = Math.sign(turn);
      drag.extreme = { x: event.clientX, t: event.timeStamp };
    }
    for (const point of event.getCoalescedEvents?.() || []) samples.push({ x: point.clientX, t: point.timeStamp });
    samples.push({ x: event.clientX, t: event.timeStamp });
    while (samples.length > 1 && samples[0].t < event.timeStamp - 100) samples.shift();
    motion.place(drag.start - dx / drag.spacing);
  }

  function releasePointer() {
    const id = drag?.id;
    drag = null;
    if (id != null && stage?.hasPointerCapture(id)) stage.releasePointerCapture(id);
  }

  function pointerEnd(event: PointerEvent) {
    if (!drag || event.pointerId !== drag.id || (event.type === 'lostpointercapture' && event.target !== stage)) return;
    const released = event.type === 'pointerup';
    // Some touch devices report lift coordinates after rolling off the glass.
    if (released && (!drag.moved || event.pointerType !== 'touch')) pointerMove(event);
    const gesture = drag;
    releasePointer();
    const first = gesture.samples.find(sample => sample.t >= event.timeStamp - 100);
    const last = gesture.samples[gesture.samples.length - 1];
    if (released && !gesture.moved && !gesture.caught && gesture.slot != null
      && Math.abs(event.clientX - gesture.origin.x) <= 6 && Math.abs(event.clientY - gesture.y) <= 10) {
      activateSleeve(gesture.slot);
    } else {
      const elapsed = first ? event.timeStamp - first.t : 0;
      const distance = first ? first.x - last.x : 0;
      const direction = released ? gesture.direction : 0;
      const velocity = distance * direction >= 10 && elapsed >= 8 ? distance / gesture.spacing / elapsed : 0;
      motion.settle(velocity, event.pointerType === 'touch', direction, gesture.spacing);
    }
  }

  function activateSleeve(slot: number) {
    if (slot === center) void select(current.albumId);
    else go(slot);
  }

  function scrollIndex(event: WheelEvent) {
    if (event.ctrlKey || Math.abs(event.deltaX) >= Math.abs(event.deltaY)) return;
    if (indexBar.scrollWidth <= indexBar.clientWidth) return;
    event.preventDefault();
    indexBar.scrollLeft += event.deltaY;
  }

  function wheel(event: WheelEvent) {
    const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
    if (!delta || event.ctrlKey) return;
    event.preventDefault();
    if (drag || busy || closing || albums.length < 2) return;
    const unit = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 40 : event.deltaMode === WheelEvent.DOM_DELTA_PAGE ? stage.clientWidth : 1;
    motion.wheel(delta * unit);
  }

  function anchor() {
    const button = getLauncher();
    return (button?.querySelector('.cover') || button)?.getBoundingClientRect();
  }

  function panelOrigin() {
    const dest = anchor();
    const box = dialog.getBoundingClientRect();
    panel.style.transformOrigin = dest?.width ? `${dest.x + dest.width / 2 - box.x}px ${dest.y + dest.height / 2 - box.y}px` : '50% 70%';
  }

  async function close(played = false) {
    if (closing || !dialog?.open) return;
    closing = true;
    releasePointer();
    motion.stop();
    panelAnimation?.cancel();
    if (!reduced()) {
      panelOrigin();
      const dest = anchor();
      const front = played && stage?.querySelector<HTMLElement>('.front');
      if (front && dest?.width && dest.height) {
        const box = front.getBoundingClientRect();
        // Keep a single sleeve in the modal's top layer as its rack dissolves.
        const face = front.cloneNode(true) as HTMLButtonElement;
        face.inert = true;
        face.style.removeProperty('transform');
        flight.replaceChildren(face);
        Object.assign(flight.style, { left: box.x + 'px', top: box.y + 'px', width: box.width + 'px', height: box.height + 'px' });
        front.style.visibility = 'hidden';
        const scale = Math.min(dest.width / box.width, dest.height / box.height);
        const dx = dest.x + dest.width / 2 - box.x - box.width / 2;
        const dy = dest.y + dest.height / 2 - box.y - box.height / 2;
        coverAnimation = flight.animate([{ transform: 'none', opacity: 1 },
          { transform: `translate(${dx}px,${dy}px) scale(${scale})`, opacity: .8 }],
          { duration: 380, easing: 'cubic-bezier(.4,0,.16,1)', fill: 'both' });
      }
      panelAnimation = panel.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'scale(.94)' }],
        { duration: played ? 240 : 180, easing: 'ease-in', fill: 'both' });
      await (coverAnimation || panelAnimation).finished.catch(() => {});
    }
    dialog?.close();
  }

  async function select(albumId?: string) {
    if (busy || closing) return;
    releasePointer();
    motion.stop();
    motion.place(center);
    busy = true;
    error = '';
    try {
      if (albumId) await playMusic({ albumId });
      else await transport('open');
      await close(Boolean(albumId));
    } catch (e) { error = String(e); }
    finally { busy = false; }
  }

  // Keep the images for nearby sleeves while flipping back and forth.
  const art = new Map<string, Promise<string | null>>();
  function thumbnail(file: string) {
    let image = art.get(file);
    if (!image) {
      image = invoke<string | null>('muso_thumbnail', { filename: file }).catch(() => null);
      art.set(file, image);
      if (art.size > 40) art.delete(art.keys().next().value!);
    }
    return image;
  }

  onMount(() => {
    motionPreference = matchMedia('(prefers-reduced-motion: reduce)');
    dialog.showModal();
    dialog.focus({ preventScroll: true });
    if (!reduced()) {
      panelOrigin();
      panelAnimation = panel.animate([{ opacity: 0, transform: 'scale(.86)' }, { opacity: 1, transform: 'none' }],
        { duration: 310, easing: 'cubic-bezier(.18,.78,.22,1)' });
    }
    let mounted = true;
    invoke<Catalog>('muso_albums').then(result => {
      if (!mounted) return;
      const playing = get(musoPlayback);
      preferredId = result.albums.find(a => a.album === playing?.album && a.artist === (playing.albumArtist || playing.artist))?.albumId ?? '';
      catalog = result;
    }).catch(e => { if (mounted) error = String(e); })
      .finally(() => { if (mounted) loading = false; });
    return () => {
      mounted = false;
      releasePointer();
      motion.stop();
      panelAnimation?.cancel();
      coverAnimation?.cancel();
    };
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} data-muso-widget aria-label="Muso Plattenkiste" class:closing on:keydown={keys} on:close={onClose}
  on:cancel|preventDefault={() => { if (!busy) void close(); }}>
  <div class="panel" bind:this={panel} inert={closing || busy}>
    <header>
      {#if searching}
        <label class="search"><Search size={16}/><input bind:this={searchInput} type="search" bind:value={search}
          aria-label="Alben durchsuchen" placeholder="Album oder Interpret suchen" maxlength="160" /></label>
      {:else}
        <button class="mode" title="Sortierung wechseln" aria-label={'Sortierung: ' + mode + '. Wechseln'} on:click={changeMode}>
          {mode}<ArrowLeftRight size={14}/>
        </button>
        <button class="new" class:active={recent} aria-pressed={recent} title="Zuletzt hinzugefügte Alben"
          disabled={!catalog.albums.some(a => a.firstSeen > cutoff)} on:click={() => { recent = !recent; }}>NEU</button>
        <div class="index" bind:this={indexBar} on:wheel|nonpassive={scrollIndex} role="group" aria-label={mode === 'Genre' ? 'Genres' : 'Album-Anfangsbuchstaben'}>
          {#if !recent}
            {#each marks as mark}
              <button aria-current={currentMark === mark ? 'true' : undefined} on:click={() => jump(mark)}>{mark}</button>
            {/each}
          {/if}
        </div>
      {/if}
      <div class="actions">
        <button class="icon" bind:this={searchButton} aria-label={searching ? 'Suche schließen' : 'Suchen'} title={searching ? 'Suche schließen' : 'Suchen'}
          aria-expanded={searching} on:click={toggleSearch}>{#if searching}<X size={16}/>{:else}<Search size={16}/>{/if}</button>
        <button class="icon" disabled={busy} aria-label="Muso öffnen" title="In Muso öffnen" on:click={() => select()}><ExpandIcon/></button>
        <button class="icon close" aria-label="Albumauswahl schließen" title="Schließen" disabled={busy} on:click={() => close()}><X size={16}/></button>
      </div>
    </header>

    {#if current}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="stage" role="group" aria-label="Plattencover durchblättern" tabindex="0" bind:this={stage}
        on:touchstart|nonpassive={event => { if (event.touches.length === 1 && event.cancelable) event.preventDefault(); }}
        class:dragging={drag?.moved} on:pointerdown={pointerDown} on:pointermove={pointerMove}
        on:pointerup={pointerEnd} on:pointercancel={pointerEnd} on:lostpointercapture={pointerEnd} on:wheel|nonpassive={wheel}>
        {#each sleeves as sleeve (sleeve.record.albumId)}
          {@const a = sleeve.record}
          {@const distance = sleeve.slot - position}
          <button class="sleeve" class:front={sleeve.slot === center} data-slot={sleeve.slot} tabindex="-1" disabled={busy}
            style:transform={pose(distance)} style:--shade={Math.min(Math.abs(distance), 5) * .13}
            style:z-index={100 - Math.round(Math.abs(distance) * 10)}
            aria-label={a.album + ' von ' + a.artist + (sleeve.slot === center ? ' abspielen' : ' auswählen')}
            on:click={event => { if (!event.detail) activateSleeve(sleeve.slot); }}>
            <span class="blank"><small>{a.artist}</small><strong>{a.album}</strong></span>
            {#if a.coverFile}
              {#await thumbnail(a.coverFile) then src}
                {#if src}<img {src} alt="" decoding="async" draggable="false" on:error={event => event.currentTarget.setAttribute('hidden', '')}/>{/if}
              {/await}
            {/if}
          </button>
        {/each}
      </div>
      <footer>
        <button class="arrow" aria-label="Vorheriges Album" disabled={busy || albums.length < 2} on:click={() => step(-1)}><ChevronLeft size={20}/></button>
        <button class="caption" disabled={busy} aria-label={current.album + ' abspielen'} title="Album abspielen" on:click={() => select(current.albumId)}>
          <small>{current.artist}</small><strong>{current.album}</strong>
        </button>
        <button class="arrow" aria-label="Nächstes Album" disabled={busy || albums.length < 2} on:click={() => step(1)}><ChevronRight size={20}/></button>
      </footer>
    {:else if !error}
      <p class="status" role="status">{loading ? 'Alben werden geladen …' : search.trim() ? 'Keine passenden Alben.' : 'Die Plattenkiste ist leer. Füge in Muso einen Musikordner hinzu.'}</p>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
  <div class="flight" aria-hidden="true" bind:this={flight}></div>
</dialog>

<style>
  dialog {
    --ink: #e8e6e1; --dim: #aaa8a3; --accent: #ff6429;
    --mono: "Cascadia Mono", "SFMono-Regular", ui-monospace, monospace;
    --size: min(39vw, 21rem, 49dvh);
    margin: auto; width: min(57rem, calc(100vw - 1.5rem)); max-width: none; max-height: 94dvh;
    padding: 0; overflow: visible; border: 0; background: transparent; color-scheme: dark; color: var(--ink);
  }
  .panel {
    max-height: 94dvh; overflow: auto; overflow-x: hidden;
    background: radial-gradient(ellipse at 50% 40%, #1b1b1a, #111110 72%);
    border: 1px solid #ffffff1a; border-radius: 12px; box-shadow: 0 25px 90px #000b;
    font-family: Inter, "Segoe UI", system-ui, sans-serif;
  }
  dialog:focus { outline: none; }
  dialog::backdrop { background: #070706b8; animation: dim-in 220ms ease-out; }
  dialog.closing::backdrop { opacity: 0; transition: opacity 230ms ease-out; }
  @keyframes dim-in { from { opacity: 0; } to { opacity: 1; } }
  .flight { position: fixed; pointer-events: none; }
  .flight :global(.sleeve) { inset: 0; margin: 0; width: 100%; height: 100%; transform: none; opacity: 1; }
  .flight :global(.sleeve::after) { display: none; }
  .stage { cursor: grab; }
  .stage.dragging, .stage.dragging .sleeve { cursor: grabbing; }
  button { color: inherit; background: transparent; }
  button:focus-visible, .stage:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  header { display: flex; align-items: center; gap: .3rem; padding: .65rem .75rem .45rem; color: var(--dim); font: 12px/1.3 var(--mono); }
  header button { flex: none; white-space: nowrap; }
  .mode, .new { display: flex; align-items: center; gap: .45rem; padding-inline: .55rem; height: 32px; border-right: 1px solid #ffffff36; }
  .new { font-size: 11px; }
  .index { display: flex; flex: 1; min-width: 0; gap: .12rem; overflow-x: auto; scrollbar-width: none; }
  .index::-webkit-scrollbar { display: none; }
  .index button { border-radius: 20px; padding: .4rem .65rem; }
  .index [aria-current="true"], .new.active { background: #2c201a; color: var(--accent); }
  .actions { display: flex; align-items: center; gap: 2px; margin-left: auto; }
  .icon, .arrow { display: grid; place-items: center; width: 36px; height: 36px; border-radius: 50%; }
  .icon { background: #20201e; }
  .close { background: transparent; }
  button:disabled { opacity: .35; }
  header button:enabled:hover, footer button:enabled:hover { color: var(--ink); background-color: #ffffff10; }
  .search { display: flex; align-items: center; gap: .6rem; padding-left: .6rem; flex: 1; min-width: 0; }
  .search input { flex: 1; min-width: 0; height: 36px; border: 0; border-bottom: 1px solid #635247; border-radius: 0; color: var(--ink); background: transparent; font: inherit; }
  .search input:focus { outline: none; border-color: var(--accent); box-shadow: none; }
  .stage { position: relative; height: calc(var(--size) + 1.75rem); overflow: hidden;
    perspective: calc(var(--size) * 3.6); touch-action: pan-y; user-select: none; }
  .sleeve { position: absolute; top: 50%; left: 50%; width: var(--size); height: var(--size);
    margin: calc(var(--size) / -2); overflow: hidden; border-radius: 3px; text-align: left;
    background: #292a27; box-shadow: 0 16px 30px -14px #000d, 0 0 0 1px #ffffff12;
    backface-visibility: hidden;
    will-change: transform; }
  .sleeve:disabled { opacity: 1; }
  .sleeve::after { content: ''; position: absolute; inset: 0; background: rgb(0 0 0 / var(--shade)); pointer-events: none; }
  .sleeve img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; pointer-events: none; }
  .blank { position: absolute; inset: 0; display: flex; flex-direction: column; justify-content: end; padding: 9%; background: linear-gradient(135deg,#31342f,#232421); }
  .blank::before { content: ''; position: absolute; top: 9%; right: 9%; width: 8px; height: 8px; border-radius: 50%; background: var(--accent); }
  .blank strong { margin-top: .35rem; font-size: clamp(14px,2.1vw,24px); font-weight: 400; }
  footer { display: flex; align-items: center; justify-content: center; gap: clamp(.5rem,3vw,2rem); padding: .2rem .75rem 1rem; text-align: center; }
  .arrow { flex: none; color: var(--dim); }
  .caption { max-width: 70%; min-width: 0; border-radius: 6px; padding: 4px 8px; }
  .caption small, .blank small { display: block; color: var(--dim); font: 10px/1.4 var(--mono); letter-spacing: .14em; text-transform: uppercase; }
  .caption strong, .caption small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .caption strong { display: block; margin-top: 3px; font-size: clamp(15px,2vw,20px); font-weight: 400; }
  .status, .error { margin: 0; padding: 1rem; text-align: center; font-size: 14px; color: var(--dim); }
  .status { min-height: calc(var(--size) + 4rem); display: grid; place-items: center; }
  .error { color: #ffb79b; }
  @media(max-width: 540px) {
    dialog { --size: min(49vw,48dvh); }
    header { gap: .1rem; padding-inline: .35rem; }
    .icon { width: 32px; }
    .caption strong { white-space: normal; line-height: 1.25; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
    .mode, .new { padding-inline: .4rem; }
  }
  @media(prefers-reduced-motion: reduce) { dialog::backdrop, dialog.closing::backdrop { animation: none; transition: none; } }
</style>
