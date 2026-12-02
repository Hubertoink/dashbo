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
  $: groups = emojiGroups.map(group => ({...group, entries: group.entries.filter(([symbol, words]) =>
    (symbol + ' ' + words).toLocaleLowerCase().includes(emojiQuery.trim().toLocaleLowerCase()))})).filter(group => group.entries.length);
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
    tab = 'emoji';
    emojiQuery = gifQuery = pasted = error = '';
    results = [];
    key = readGiphyKey();
    dialog.showModal();
  }
  function finish(text?: string) {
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
  }
  onMount(() => {
    window.addEventListener('dashbo:open-media', open);
    return () => { window.removeEventListener('dashbo:open-media', open); stopSearch(); };
  });
</script>

<dialog bind:this={dialog} class="media-picker dashbo-dialog-glass" aria-labelledby="keyboard-media-title" on:cancel|preventDefault={() => finish()}>
  <header>
    <h2 id="keyboard-media-title">Emojis und GIFs</h2>
    <button class="close" type="button" aria-label="Auswahl schließen" on:click={() => finish()}>×</button>
  </header>
  <div class="modes" role="group" aria-label="Medienart">
    <button aria-pressed={tab === 'emoji'} on:click={() => selectTab('emoji')}>Emojis</button>
    <button aria-pressed={tab === 'gif'} on:click={() => selectTab('gif')}>GIFs</button>
  </div>
  {#if tab === 'emoji'}
    <input type="search" class="search" data-no-media data-no-suggestions placeholder="Emojis suchen" aria-label="Emojis suchen" bind:value={emojiQuery} />
    <div class="content">
      {#each groups as group}<section><h3>{group.name}</h3>
        <div class="emoji-grid">{#each group.entries as [symbol, words]}
          <button type="button" aria-label={words} title={words} on:click={() => finish(symbol)}>{symbol}</button>
        {/each}</div>
      </section>{:else}<p>Keine passenden Emojis.</p>{/each}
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
    <div class="attribution"><img src={attribution} alt="Powered by GIPHY" width="132" /></div>
  {/if}
</dialog>

<style>
  .media-picker { box-sizing: border-box; position: fixed; inset: 0; width: min(460px, calc(100vw - 20px)); height: min(520px, calc(100dvh - 20px)); max-height: none; margin: auto; overflow: hidden; padding: 1rem; border: 1px solid var(--glass-edge); border-radius: var(--dialog-radius); }
  .media-picker[open] { display: flex; flex-direction: column; gap: .75rem; }
  .media-picker:global([data-touch-keyboard-open]) { bottom: var(--touch-keyboard-height); height: min(520px, calc(100dvh - var(--touch-keyboard-height) - 12px)); }
  .media-picker::backdrop { background: #090c108a; }
  header, .modes, .search-row { display: flex; align-items: center; gap: .5rem; }
  header { justify-content: space-between; }
  h2 { font-size: 1.15rem; font-weight: 650; }
  .close { font: 26px/1 system-ui; width: 42px; height: 42px; border-radius: var(--dialog-control-radius); background: #ffffff0a; }
  .modes { align-self: start; border-radius: var(--dialog-control-radius); background: #15181a; padding: 3px; }
  .modes button, .search-row button { min-height: 40px; padding: .35rem 1rem; border-radius: var(--dialog-control-radius); font-size: .85rem; }
  .modes button[aria-pressed=true], .search-row button { background: var(--dashbo-accent); color: var(--dashbo-accent-ink); }
  .search-row { align-items: stretch; }
  input { min-width: 0; min-height: 42px; border: 1px solid var(--glass-field-edge); background: var(--glass-field); border-radius: var(--dialog-control-radius); }
  .search-row input { flex: 1; }
  button:disabled { opacity: .46; }
  .content { min-height: 0; overflow-y: auto; overscroll-behavior: contain; }
  h3, p, a { font-size: .84rem; }
  h3 { margin: .15rem 0 .4rem; color: #c1c9ca; }
  section + section { margin-top: .75rem; }
  .emoji-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(44px, 1fr)); gap: .2rem; }
  .emoji-grid button { min-height: 44px; border-radius: var(--dialog-control-radius); background: #ffffff07; font: 23px/1 "Segoe UI Emoji", sans-serif; }
  .emoji-grid button:hover { background: #ffffff18; }
  .gifs { display: grid; gap: .8rem; align-content: start; }
  p { color: #c3cccd; }
  a { color: var(--dashbo-accent-light); text-decoration: underline; }
  .gif-grid { display: grid; grid-template-columns: 1fr 1fr; gap: .55rem; }
  .gif-grid button { min-width: 0; border-radius: var(--dialog-control-radius); overflow: hidden; background: #111415; text-align: left; }
  .gif-grid img { width: 100%; height: 92px; object-fit: contain; }
  .gif-grid small { display: block; padding: .2rem .4rem; }
  .attribution { margin-top: auto; align-self: flex-end; }
  @media (max-height: 520px) { .media-picker[open] { gap: .3rem; padding: .5rem; } }
</style>
