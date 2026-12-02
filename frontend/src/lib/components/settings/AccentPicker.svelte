<script lang="ts">
  import { accent, accentInk, chooseAccent, DEFAULT_ACCENT } from '$lib/accent';
  import { settingsDraft } from '$lib/settingsDraft';
  import { onMount } from 'svelte';

  const draft = settingsDraft();
  let initial = DEFAULT_ACCENT, selected = DEFAULT_ACCENT;
  let shell: HTMLElement | null = null;
  onMount(() => {
    shell = document.querySelector('.settings-shell');
    const unsubscribe = accent.subscribe(value => {
      initial = value;
      selected = draft.hydrate('accent', value);
    });
    return () => {
      unsubscribe();
      for (const name of ['--dashbo-accent', '--dashbo-accent-ink', '--dashbo-accent-light']) shell?.style.removeProperty(name);
    };
  });
  $: if (shell) {
    shell.style.setProperty('--dashbo-accent', selected);
    shell.style.setProperty('--dashbo-accent-ink', accentInk(selected));
    shell.style.setProperty('--dashbo-accent-light', 'color-mix(in srgb, var(--dashbo-accent) 48%, white)');
    draft.track('accent', 'Akzentfarbe', initial, selected, chooseAccent);
  }

  const colors = [
    { name: 'Jade (Standard)', hex: DEFAULT_ACCENT },
    { name: 'Blau', hex: '#77aaff' },
    { name: 'Lavendel', hex: '#b59aee' },
    { name: 'Koralle', hex: '#f48e80' },
    { name: 'Gold', hex: '#e5b961' }
  ];
</script>

<fieldset>
  <legend class="text-sm text-white/80">Akzentfarbe</legend>
  <p class="mb-2 mt-1 text-xs text-white/55">Für Schaltflächen und Auswahl auf diesem Gerät.</p>
  <div class="palette">
    {#each colors as color}
      <button type="button" class="swatch" aria-label={color.name} title={color.name}
        aria-pressed={selected === color.hex} style:--swatch={color.hex} style:color={accentInk(color.hex)}
        on:click={() => selected = color.hex}>
        {#if selected === color.hex}<svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3.5 8 3 3 6-6"/></svg>{/if}
      </button>
    {/each}
    <label class="custom">
      <input type="color" aria-label="Eigene Akzentfarbe" bind:value={selected} />
      Eigene Farbe
    </label>
    <output aria-label="Gewählte Akzentfarbe">{selected.toUpperCase()}</output>
  </div>
</fieldset>

<style>
  .palette { display: flex; flex-wrap: wrap; align-items: center; gap: .35rem; }
  .swatch { width: 35px; height: 35px; display: grid; place-items: center; border-radius: 50%; background: var(--swatch); border: 4px solid #252828; }
  .swatch[aria-pressed="true"] { box-shadow: 0 0 0 1px var(--dashbo-accent-light); }
  svg { width: 17px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .custom { position: relative; display: inline-flex; align-items: center; min-height: 37px; gap: .5rem; border: 1px solid #ffffff30; border-radius: 8px; padding: 0 .65rem; font-size: 13px; }
  .custom::before { content: ''; width: 14px; height: 14px; border: 1px solid #ffffff5a; border-radius: 4px; background: var(--dashbo-accent); }
  .custom:focus-within { outline: 2px solid var(--dashbo-accent-light); }
  input { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; cursor: pointer; }
  output { margin-left: .25rem; font: 11px ui-monospace, monospace; color: #b6bfbb; }
</style>
