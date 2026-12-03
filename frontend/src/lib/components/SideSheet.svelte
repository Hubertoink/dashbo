<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { fly } from 'svelte/transition';
  import SheetIcon from './SheetIcon.svelte';

  export let title: string;
  export let icon: 'calendar' | 'task' | 'note' | 'trash' | 'repeat' | 'search' | 'field' = 'calendar';
  export let onClose: () => void;
  export let tone: 'light'|'dark' = 'light';
  export let subtitle = '';
  export let formId = '';
  export let primaryLabel = '';
  export let onPrimary: () => void = () => {};
  export let cancelLabel = 'Abbrechen';
  export let onSecondary: (() => void) | undefined = undefined;
  export let disabled = false;
  export let busy = false;
  export let danger = false;
  export let fitContent = false;
  let panel: HTMLDialogElement;
  let heading: HTMLHeadingElement;
  let startedOutside = false;

  function outside(e: PointerEvent) {
    if (e.target !== panel) return false;
    const r = panel.getBoundingClientRect();
    return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
  }
  function dismiss() { if (!busy) onClose(); }
  function leave(node: HTMLDialogElement) {
    const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
    return fly(node, {x: 24, duration: reduced ? 0 : 160});
  }
  function keepTabInPanel(e: KeyboardEvent) {
    if (e.key !== 'Tab') return;
    const controls = Array.from(panel.querySelectorAll<HTMLElement>(
      'button:not(:disabled), input:not(:disabled), textarea:not(:disabled), select:not(:disabled), a[href], [tabindex="0"]'
    )).filter(el => el.tabIndex >= 0 && el.getClientRects().length > 0);
    const first = controls[0];
    const last = controls[controls.length - 1];
    if (!first || !last) return;
    if (e.shiftKey && (document.activeElement === first || document.activeElement === heading)) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  }
  onMount(() => {
    const previous = document.activeElement;
    const dialog = panel;
    dialog.showModal();
    const input = panel.querySelector<HTMLElement>('[data-sheet-focus]');
    (input && !matchMedia('(pointer:coarse)').matches ? input : heading).focus({preventScroll:true});
    return () => {
      dialog.close();
      void tick().then(() => {
        if (document.querySelector('dialog:modal')) return;
        const opener = previous instanceof HTMLElement && previous !== document.body && previous.isConnected
          ? previous : document.querySelector<HTMLElement>('[data-sheet-return]');
        opener?.focus({preventScroll:true});
      });
    };
  });
</script>

<dialog class="dashbo-sheet dashbo-dialog-glass" class:compact={fitContent} data-background-tone={tone} bind:this={panel} aria-label={title} aria-modal="true"
  out:leave|global
  on:keydown={keepTabInPanel}
  on:cancel|preventDefault={dismiss}
  on:pointerdown={(e) => startedOutside = outside(e)}
  on:pointerup={(e) => { if (startedOutside && outside(e)) dismiss(); startedOutside = false; }}>
  <div class="sheet-layout">
    <header>
      <span class="sheet-symbol"><SheetIcon name={icon} size={30} /></span>
      <div class="sheet-heading">
        <h2 tabindex="-1" bind:this={heading} class:sr-only={$$slots.titleField}>{title}</h2>
        <slot name="titleField" />
        {#if subtitle}<p>{subtitle}</p>{/if}
      </div>
      <div class="sheet-actions">
        <button type="button" class="sheet-icon-button" aria-label="Schließen" on:click={dismiss} disabled={busy}><SheetIcon name="close" /></button>
        <slot name="headerActions" />
      </div>
    </header>
    <div class="sheet-body hover-scroll"><slot /></div>
    {#if primaryLabel || $$slots.footer}
      <footer>
        <slot name="footer">
          <button type="button" class="sheet-secondary" on:click={() => (onSecondary ?? onClose)()} disabled={busy}>{cancelLabel}</button>
          <button type={formId ? 'submit' : 'button'} form={formId || undefined} class:sheet-danger={danger} class="sheet-primary" on:click={() => { if (!formId) onPrimary(); }} disabled={disabled || busy}><SheetIcon name={danger ? 'trash' : formId.includes('event') ? 'calendar' : 'check'} size={19} />{primaryLabel}</button>
        </slot>
      </footer>
    {/if}
  </div>
</dialog>

<style>
  .dashbo-sheet {
    --sheet-accent: var(--dashbo-accent, #9be0c2);
    --sheet-light: var(--dashbo-accent-light, #aae8d3);
    --sheet-ink: var(--dashbo-accent-ink, #133028);
    position: fixed;
    inset: auto clamp(16px,4.7vw,50px) clamp(16px,5.94vh,53px) auto;
    width: min(454px, calc(100vw - 32px));
    height: min(758px, calc(100dvh - clamp(16px,5.94vh,53px) - 16px));
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    overflow: hidden;
    border: 1px solid var(--glass-edge);
    border-radius: var(--dialog-radius);
  }
  .dashbo-sheet[open] { animation: sheet-in .24s cubic-bezier(.2,.8,.25,1); }
  .dashbo-sheet::backdrop { background: rgb(6 11 22 / 24%); transition:background-color 160ms ease; }
  .dashbo-sheet:global([inert])::backdrop { background:transparent; }
  .sheet-layout { height: 100%; display: flex; flex-direction: column; min-width: 0; }
  header {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px 25px 14px;
  }
  .sheet-symbol {
    display: grid;
    place-items: center;
    flex: none;
    width: 58px;
    height: 62px;
    border: 1px solid color-mix(in srgb,var(--sheet-light) 29%,transparent);
    border-radius: var(--dialog-control-radius);
    color: var(--sheet-light);
    background: linear-gradient(150deg,color-mix(in srgb,var(--sheet-accent) 24%,transparent),color-mix(in srgb,var(--sheet-accent) 9%,transparent));
    box-shadow: inset 0 1px 0 #ffffff10;
  }
  .sheet-heading { flex: 1; min-width: 0; }
  h2 { margin: 0; font-size: 23px; font-weight: 640; letter-spacing: -.035em; line-height: 1.16; overflow-wrap: anywhere; outline: none; }
  .sheet-heading p { margin: 5px 0 0; color: var(--glass-muted); font-size: 13px; line-height: 1.25; }
  .sheet-body {
    flex: 1;
    min-height: 0;
    padding: 0 26px 12px;
    overflow: auto;
    overscroll-behavior: contain;
  }
  footer {
    flex: none;
    display: grid;
    grid-template-columns: minmax(0, .41fr) minmax(0, .59fr);
    gap: 12px;
    padding: 12px 16px max(16px,env(safe-area-inset-bottom));
  }
  .dashbo-sheet :global(.sheet-icon-button) {
    display: grid; place-items: center; flex: none;
    width: 34px; height: 34px; border-radius: var(--dialog-control-radius);
    border: 1px solid #ffffff25; color: #ededeb; background: #ffffff0f;
  }
  .sheet-actions { display: grid; justify-items: center; align-self: flex-start; gap: 7px; flex: none; }
  .dashbo-sheet :global(.sheet-icon-button:hover), .sheet-secondary:hover { background: #ffffff24; }
  .sheet-primary,.sheet-secondary {
    display: inline-flex; align-items: center; justify-content: center; gap: 9px;
    min-height: 52px; padding: 0 10px; border-radius: var(--dialog-control-radius); font-weight: 610; font-size: 15px;
  }
  .sheet-primary { background: var(--sheet-accent); color: var(--sheet-ink); border: 1px solid #ffffff30; }
  .sheet-primary:hover:not(:disabled) { box-shadow: inset 0 0 0 2px var(--sheet-ink); }
  .sheet-danger,.sheet-danger:hover:not(:disabled) { background: #f19897; color: #321413; }
  .sheet-secondary { background: #ffffff0d; border: 1px solid #ffffff27; color: #e7e8e5; }
  .dashbo-sheet :global(button:disabled) { opacity: .58; cursor: not-allowed; }
  .dashbo-sheet :global(:focus-visible) { outline: 2px solid var(--sheet-light); outline-offset: 2px; }
  .dashbo-sheet :global(.sheet-form) { display: grid; grid-template-columns: minmax(0,1fr); align-content: start; gap: 14px; }
  .dashbo-sheet :global(.sheet-form > *) { min-width: 0; grid-column: auto; }
  .dashbo-sheet :global(.sheet-label) { display: block; margin: 0 0 6px; font-size: 13px; font-weight: 560; line-height: 1.2; color: #ededeb; }
  .dashbo-sheet :global(input:not(.sheet-title-input):not([type=checkbox]):not([type=radio]):not([type=color])),
  .dashbo-sheet :global(textarea),.dashbo-sheet :global(select) {
    min-width: 0; max-width: 100%; border: 1px solid var(--glass-field-edge); border-radius: var(--dialog-control-radius);
    color: #f4f7fb; background: var(--glass-field); font-size: 14px;
  }
  .dashbo-sheet :global(input:not(.sheet-title-input):not([type=checkbox]):not([type=radio]):not([type=color])),.dashbo-sheet :global(select) { min-height: 41px; }
  .dashbo-sheet :global(input::placeholder),.dashbo-sheet :global(textarea::placeholder) { color: var(--glass-muted); opacity: 1; }
  .dashbo-sheet :global(textarea) { resize: vertical; }
  .dashbo-sheet :global(.sheet-field) { width: 100%; padding: 9px 12px; }
  @keyframes sheet-in { from {opacity:0; transform:translateX(42px)} to {opacity:1; transform:translateX(0)} }
  @media(min-width:601px) {
    header { gap: 32px; padding: 25px 66px 27px 25px; }
    .sheet-actions { position: absolute; top: 19px; right: 20px; }
  }
  @media(max-width:600px) {
    .dashbo-sheet { inset: var(--window-bar-height,0px) 0 0; width: 100%; height: calc(100dvh - var(--window-bar-height,0px)); border: 0; border-radius: 0; }
    .sheet-body { padding-inline: 20px; }
    header { padding: max(14px,env(safe-area-inset-top)) 20px 19px; gap: 12px; }
    .sheet-symbol { width: 49px; height: 51px; }
    h2 { font-size: 21px; }
  }
  .dashbo-sheet.compact {
    --compact-limit:calc(100dvh - var(--sheet-bottom,clamp(16px,5.94vh,53px)) - var(--window-bar-height,0px) - 16px);
    top:auto;height:auto;max-height:var(--compact-limit);
  }
  .compact .sheet-layout {height:auto;max-height:calc(var(--compact-limit) - 2px);}
  .compact .sheet-body {flex:0 1 auto;}
  @media(max-width:600px) {
    .dashbo-sheet.compact {--compact-limit:calc(100dvh - var(--window-bar-height,0px) - var(--sheet-bottom,0px));border-radius:var(--dialog-radius) var(--dialog-radius) 0 0;}
  }
  @media(prefers-reduced-motion:reduce) { .dashbo-sheet[open] { animation:none; } .dashbo-sheet::backdrop {transition:none;} }
</style>
