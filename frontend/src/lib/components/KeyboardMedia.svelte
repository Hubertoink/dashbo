<script lang="ts">
  import { onMount } from 'svelte';
  import { keyboardPreferences } from '$lib/keyboard/preferences';
  import { emojiGroups } from '$lib/keyboard/emoji';
  import { fetchGifs, giphyLink, readGiphyKey, type GifResult } from '$lib/keyboard/giphy';
  import attribution from '$lib/keyboard/powered-by-giphy.png';

  type Destination = {field: HTMLInputElement | HTMLTextAreaElement; start: number | null; end: number | null};
  let dialog: HTMLDialogElement;
  let destination: Destination | null = null;
  let tab: 'emoji' | 'gif' = 'emoji';
  let emojiQuery = '', gifQuery = '', pasted = '', key = '', error = '';
  let results: GifResult[] = [];
  let request: AbortController | null = null;
  let loading = false;
  let category = emojiGroups[0].name;
  let recent: string[] = [];
  const recentKey = 'dashbo_keyboard_recent_emoji';
  const allEntries = emojiGroups.flatMap(group => group.entries);
  $: entries = emojiQuery.trim()
    ? allEntries.filter(([symbol, words]) => (symbol + ' ' + words).toLocaleLowerCase().includes(emojiQuery.trim().toLocaleLowerCase()))
    : category === 'Zuletzt' ? recent.flatMap(symbol => allEntries.filter(entry => entry[0] === symbol))
    : emojiGroups.find(group => group.name === category)?.entries ?? [];

  function chooseEmoji(symbol: string) {
    recent = [symbol, ...recent.filter(item => item !== symbol)].slice(0, 24);
    try { localStorage.setItem(recentKey, JSON.stringify(recent)); } catch { /* Optional device history. */ }
    finish(symbol);
  }
  $: pastedUrl = giphyLink(pasted.trim());

  function stopSearch() {
    request?.abort();
    request = null;
    loading = false;
  }
  async function search() {
    stopSearch();
    const current = new AbortController();
    request = current;
    loading = true;
    error = '';
    results = [];
    try {
      const found = await fetchGifs(key, gifQuery.trim(), $keyboardPreferences.language, current.signal);
      if (current === request) results = found;
    }
    catch (e) {
      if (!current.signal.aborted) error = e instanceof TypeError ? 'Keine Verbindung zu GIPHY.' : String(e instanceof Error ? e.message : e);
    } finally { if (request === current) loading = false; }
  }
  function selectTab(next: typeof tab) {
    if (tab === next) return;
    tab = next;
    if (next === 'gif' && key) void search();
    else stopSearch();
  }
  function open(event: Event) {
    const target = (event as CustomEvent<Destination>).detail;
    const field = target?.field;
    if (!(field instanceof HTMLTextAreaElement || field instanceof HTMLInputElement && ['text', 'search'].includes(field.type)) ||
        field.readOnly || field.disabled || !field.isConnected || dialog.open) return;
    destination = target;
    category = recent.length ? 'Zuletzt' : emojiGroups[0].name;
    tab = 'emoji';
    emojiQuery = gifQuery = pasted = error = '';
    results = [];
    key = readGiphyKey();
    dialog.showModal();
  }
  function finish(text?: string, resume = true) {
    const target = destination;
    destination = null;
    stopSearch();
    key = '';
    dialog.close();
    if (!target?.field.isConnected || target.field.disabled || target.field.readOnly) return;
    const {field, start, end} = target;
    field.focus({preventScroll: true});
    const begin = start ?? field.value.length;
    field.setSelectionRange(begin, end ?? begin);
    if (text) document.execCommand('insertText', false, text);
    if (resume) window.dispatchEvent(new CustomEvent('dashbo:resume-keyboard', {detail: field}));
  }
  onMount(() => {
    try {
      const saved = JSON.parse(localStorage.getItem(recentKey) || '[]');
      if (Array.isArray(saved)) recent = saved.filter(item => allEntries.some(([symbol]) => symbol === item)).slice(0, 24);
    } catch { /* Start without history when unavailable. */ }
    window.addEventListener('dashbo:open-media', open);
    return () => { window.removeEventListener('dashbo:open-media', open); stopSearch(); };
  });
</script>

<dialog bind:this={dialog} class="media-picker" aria-label="Emojis und GIFs" on:cancel|preventDefault={() => finish(undefined, false)}>
  <div class="modes" role="group" aria-label="Medienart">
    <button aria-pressed={tab === 'emoji'} on:click={() => selectTab('emoji')}>Emojis</button>
    <button aria-pressed={tab === 'gif'} on:click={() => selectTab('gif')}>GIFs</button>
    {#if tab === 'emoji'}
      {#each [...(recent.length ? ['Zuletzt'] : []), ...emojiGroups.map(group => group.name)] as name}
        <button aria-pressed={category === name && !emojiQuery} on:click={() => { category = name; emojiQuery = ''; }}>{name}</button>
      {/each}
    {/if}
  </div>
  {#if tab === 'emoji'}
    <input type="search" data-no-media data-no-suggestions placeholder="Emojis suchen" aria-label="Emojis suchen" bind:value={emojiQuery} />
    <div class="content">
      <div class="emoji-grid">{#each entries as [symbol, words]}
        <button type="button" aria-label={words} title={words} on:click={() => chooseEmoji(symbol)}>{symbol}</button>
      {:else}<p>Keine passenden Emojis.</p>{/each}</div>
    </div>
  {:else}
    <div class="content gifs">
      {#if key}
        <form class="search-row" on:submit|preventDefault={search}>
          <input type="search" data-no-media data-no-suggestions placeholder="GIFs suchen" aria-label="GIFs suchen" bind:value={gifQuery} />
          <button type="submit">Suchen</button>
        </form>
        <p aria-live="polite">{loading ? 'GIFs werden geladen …' : error || (results.length ? 'Antippen, um den GIF-Link einzufügen.' : 'Keine GIFs gefunden.')}</p>
        <div class="gif-grid">{#each results as gif}
          <button type="button" aria-label={gif.title} title={gif.title} on:click={() => finish(gif.url)}>
            <img src={gif.preview} loading="lazy" referrerpolicy="no-referrer" alt={gif.title} />
            {#if gif.creator}<small>@{gif.creator}</small>{/if}
          </button>
        {/each}</div>
      {:else}
        <p>Für die GIF-Suche in Dashbo hinterlege deinen GIPHY-Schlüssel in den Tastatureinstellungen. Einen vorhandenen GIPHY-Link kannst du direkt einfügen.</p>
        <a href="https://giphy.com/" target="_blank" rel="noopener noreferrer">GIPHY öffnen ↗</a>
        <form class="search-row" on:submit|preventDefault={() => pastedUrl && finish(pastedUrl)}>
          <input data-no-media data-no-suggestions type="url" aria-label="GIPHY-Link" placeholder="GIPHY-Link" bind:value={pasted} />
          <button disabled={!pastedUrl}>Einfügen</button>
        </form>
      {/if}
    </div>
  {/if}
  <footer>
    <button type="button" aria-label="Zur Buchstabentastatur" on:click={() => finish()}>ABC</button>
    {#if tab === 'gif'}<img src={attribution} alt="Powered by GIPHY" width="132" />{/if}
    <button type="button" aria-label="Auswahl schlie�en" on:click={() => finish(undefined, false)}>
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>
    </button>
  </footer>
</dialog>

<style>
  .media-picker {
    box-sizing: border-box; position: fixed; inset: auto 0 0; width: 100%; max-width: none;
    height: min(300px, 85dvh); max-height: none; margin: 0;
    padding: 8px max(12px, calc((100vw - 1080px)/2)) max(8px, env(safe-area-inset-bottom));
    border: 0; border-top: 1px solid #ffffff27; background: rgb(10 10 10 / 88%);
    backdrop-filter: blur(28px); color: #fafafa; color-scheme: dark;
  }
  .media-picker[open] { display: flex; flex-direction: column; gap: 6px; }
  .media-picker:global([data-touch-keyboard-open]) { bottom: var(--touch-keyboard-height); max-height: calc(100dvh - var(--touch-keyboard-height)); }
  .media-picker::backdrop { background: transparent; }
  .modes, footer, .search-row { display: flex; align-items: center; gap: 8px; }
  .modes { overflow-x: auto; scrollbar-width: none; flex: none; }
  .modes button, footer button { background: transparent; min-height: 36px; border: 0; padding: 4px 8px;
    color: #aaa; text-transform: uppercase; font-size: 12px; font-weight: 500; letter-spacing: .06em; white-space: nowrap; }
  .modes button[aria-pressed=true], button:hover { color: white; }
  .modes button:nth-child(3) { border-left: 1px solid #ffffff27; }
  footer { margin-top: auto; justify-content: space-between; }
  footer button { min-width: 48px; display: grid; place-items: center; }
  input { min-width: 0; padding: 8px; min-height: 36px; border: 0; border-bottom: 1px solid #ffffff35; background: transparent; }
  .search-row input { flex: 1; }
  .search-row button { padding: .5rem 1rem; border-radius: 22px; background: white; color: black; }
  button:disabled { opacity: .46; }
  .content { min-height: 0; overflow-y: auto; overscroll-behavior: contain; }
  .emoji-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(46px, 1fr)); gap: 3px; }
  .emoji-grid button { min-height: 46px; border-radius: 10px; background: transparent; font: 28px/1 "Segoe UI Emoji", sans-serif; }
  .emoji-grid button:hover { background: #ffffff16; }
  .emoji-grid p { grid-column: 1 / -1; }
  .gifs { display: grid; gap: .6rem; align-content: start; }
  p, a { font-size: .86rem; color: #ccc; }
  a { text-decoration: underline; }
  .gif-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: 6px; }
  .gif-grid button { min-width: 0; border-radius: 8px; overflow: hidden; background: #191919; text-align: left; }
  .gif-grid img { width: 100%; height: 84px; object-fit: contain; }
  .gif-grid small { display: block; padding: .2rem .4rem; }
</style>
