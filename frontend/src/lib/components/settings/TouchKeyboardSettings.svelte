<script lang="ts">
  import { chooseKeyboard, keyboardPreferences, type KeyboardPreferences } from '$lib/keyboard/preferences';
  import { settingsDraft } from '$lib/settingsDraft';
  import { readGiphyKey, saveGiphyKey } from '$lib/keyboard/giphy';
  import { onMount } from 'svelte';

  const draft = settingsDraft();
  let initial: KeyboardPreferences, prefs: KeyboardPreferences;
  let initialKey = '', giphyKey = '', ready = false;
  onMount(() => {
    initialKey = readGiphyKey();
    giphyKey = draft.hydrate('giphy-key', initialKey);
    const unsubscribe = keyboardPreferences.subscribe(value => {
      initial = value;
      prefs = { ...draft.hydrate('keyboard', value) };
    });
    ready = true;
    return unsubscribe;
  });
  $: if (ready) {
    draft.track('keyboard', 'Bildschirmtastatur', initial, prefs, chooseKeyboard);
    draft.track('giphy-key', 'GIPHY-Schlüssel', initialKey, giphyKey.trim(), saveGiphyKey);
  }
</script>

<fieldset class="keyboard-settings">
  <legend class="sr-only">Bildschirmtastatur</legend>
  <div class="setting-row"><span class="text-sm text-white/80">Bildschirmtastatur</span>
    <a class="info" href="https://github.com/hodgef/simple-keyboard#license" target="_blank" rel="noopener noreferrer" aria-label="Open-Source-Informationen zu simple-keyboard" title="simple-keyboard · MIT-Lizenz"><span aria-hidden="true">i</span></a>
  </div>
  {#if ready}
  <div class="setting-row">
    <p class="text-xs text-white/60">Beim Antippen eines Textfelds mit Finger oder Stift öffnen.</p>
    <button class="switch" type="button" role="switch" aria-label="Bildschirmtastatur" aria-checked={prefs.enabled}
      on:click={() => prefs = {...prefs, enabled: !prefs.enabled}}><span></span></button>
  </div>
  {#if prefs.enabled}
    <div class="choices">
      <label>Belegung
        <select bind:value={prefs.language}>
          <option value="de">Deutsch · QWERTZ</option><option value="en">English · QWERTY</option>
        </select>
      </label>
      <label>Tastengröße
        <select bind:value={prefs.size}>
          <option value="compact">Kompakt</option><option value="normal">Standard</option><option value="large">Groß</option>
        </select>
      </label>
    </div>
    <label class="mouse-choice"><input type="checkbox" bind:checked={prefs.mouse} /> Auch per Mausklick öffnen</label>
    <details class="giphy"><summary>GIF-Suche mit GIPHY</summary>
      <label>GIPHY-API-Schlüssel <input type="password" autocomplete="off" spellcheck="false" bind:value={giphyKey} /></label>
      <a href="https://developers.giphy.com/dashboard/" target="_blank" rel="noopener noreferrer">API-Schlüssel bei GIPHY erstellen ↗</a>
    </details>
  {/if}
  {/if}
</fieldset>

<style>
  .keyboard-settings { display: grid; gap: .55rem; min-width: 0; }
  legend { margin-bottom: .3rem; }
  .setting-row { display: flex; align-items: center; justify-content: space-between; gap: .8rem; }
  .switch { display: grid; align-items: center; width: 44px; height: 24px; flex: none; padding: 2px; border-radius: 20px; background: #ffffff33; }
  .switch[aria-checked=true] { background: var(--dashbo-accent); }
  .switch span { width: 20px; height: 20px; background: white; border-radius: 50%; }
  .switch[aria-checked=true] span { justify-self: end; }
  .choices { display: flex; flex-wrap: wrap; gap: .45rem .7rem; }
  .choices label { display: grid; gap: .2rem; color: #eee; font-size: .75rem; }
  .choices select { padding: .3rem 1.8rem .3rem .5rem; border-radius: .45rem; color-scheme: dark; background-color: #262c2d; font-size: .8rem; }
  .mouse-choice { display: flex; gap: .45rem; align-items: center; font-size: .8rem; }
  .mouse-choice input { accent-color: var(--dashbo-accent); }
  details { color: #ffffff92; font-size: .7rem; }
  summary { cursor: pointer; }
  .info { display: grid; place-items: center; width: 40px; height: 36px; border-radius: .6rem; color: #b6b9b9; }
  .info:hover { background: #ffffff10; color: white; }
  .info span { display: grid; place-items: center; width: 18px; height: 18px; border: 1.5px solid currentColor; border-radius: 50%; font: 600 13px/1 var(--app-font); }
  .giphy label { display: grid; gap: .3rem; padding: .6rem 0; color: #ddd; }
  .giphy input { border-radius: .5rem; border: 1px solid #ffffff24; background: #262c2d; color: white; }
  .giphy a { color: var(--dashbo-accent-light); text-decoration: underline; }
</style>
