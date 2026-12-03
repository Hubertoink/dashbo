<script lang="ts">
  import { tick } from 'svelte';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import Check from '@lucide/svelte/icons/check';
  export let label: string;
  export let options: readonly string[];
  export let selectedIndex: number;
  export let onChoose: (index: number) => void;
  export let disabled = false;
  let picker: HTMLElement;
  let trigger: HTMLButtonElement;
  let expanded = false;

  async function openMenu() {
    expanded = true;
    await tick();
    picker?.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]')[selectedIndex]?.focus();
  }
  function choose(index: number) {
    expanded = false;
    trigger.focus();
    if (index !== selectedIndex) onChoose(index);
  }
  function navigate(e: KeyboardEvent, index: number) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      expanded = false;
      trigger.focus();
    } else if (['ArrowDown','ArrowUp','Home','End'].includes(e.key)) {
      e.preventDefault();
      const next = e.key === 'Home' ? 0 : e.key === 'End' ? options.length - 1
        : (index + (e.key === 'ArrowDown' ? 1 : -1) + options.length) % options.length;
      picker.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]')[next]?.focus();
    }
  }
</script>
<svelte:window on:pointerdown={e => { if (expanded && !picker.contains(e.target as Node)) expanded = false; }}/>
<div class="picker" bind:this={picker} on:focusout={e => { if (!picker.contains(e.relatedTarget as Node | null)) expanded = false; }}>
  <span class="sheet-label">{label}</span>
  <button type="button" class="picker-trigger" bind:this={trigger} {disabled} aria-haspopup="menu" aria-expanded={expanded}
    aria-label={`${label}: ${options[selectedIndex]}`} on:click={() => expanded ? expanded = false : openMenu()}
    on:keydown={e => { if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); void openMenu(); } }}>
    {options[selectedIndex]} <ChevronDown size={16} aria-hidden="true"/>
  </button>
  {#if expanded}
    <div class="picker-menu" role="menu" aria-label={label + " auswählen"}>
      {#each options as target, i}
        <button type="button" role="menuitemradio" aria-checked={selectedIndex === i} tabindex={selectedIndex === i ? 0 : -1}
          on:keydown={e => navigate(e,i)} on:click={() => choose(i)}>
          {target}{#if selectedIndex === i}<Check size={16} aria-hidden="true"/>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>
<style>
  .sheet-label { display:block; font-size:12px; color:inherit; margin-bottom:4px; }
  .picker { position:relative; }
  .picker-trigger,.picker-menu button { display:flex;align-items:center;justify-content:space-between;gap:12px;width:100%;padding:10px 12px;text-align:left;font-size:14px; }
  .picker-trigger { color:inherit;background:#ffffff08;border:1px solid #ffffff26;border-radius:9px;min-height:42px; }
  .picker-menu { position:absolute;z-index:3;inset:auto 0 auto;margin-top:4px;padding:4px;background:#1a1b1d;color:#fafafa;border:1px solid #ffffff26;border-radius:11px;box-shadow:0 6px 20px #0005; }
  .picker-menu button { border-radius:7px; }
  .picker-menu button:hover,.picker-menu button:focus-visible { background:#ffffff13; }
  .picker-menu [aria-checked=true] { color:var(--sheet-light,#fff); }
</style>
