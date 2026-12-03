<script lang="ts">
  import { onMount, tick } from 'svelte';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import Check from '@lucide/svelte/icons/check';
  import { listTags, listPersons, type EventDto, type TagDto, type PersonDto } from '$lib/api';
  import { isDesktop } from '$lib/desktop';
  import { defaultFamilyCalendar } from '$lib/defaultCalendar';

  export let event: EventDto | null = null;
  export let webCalendarId: number | null = null;
  export let prefillCalendarId: number | null = null;
  export let ready = false;
  export let disabled = false;
  export let tags: TagDto[] = [];
  export let persons: PersonDto[] = [];
  export let onTargetChange: () => void;

  let familyId: number | null = null;
  let alive = true;
  let request = 0;
  let issue = '';
  let lookupFailed = false;
  let initialized = false;
  let selecting = false;
  const desktop = isDesktop();
  const targets = ['Familien-Webkalender · dashbohub.de', 'Lokaler Kalender'];
  let picker: HTMLElement;
  let trigger: HTMLButtonElement;
  let expanded = false;
  $: selectedIndex = webCalendarId == null ? 1 : 0;

  async function openMenu() {
    expanded = true;
    await tick();
    picker?.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]')[selectedIndex]?.focus();
  }
  function choose(index: number) {
    expanded = false;
    trigger.focus();
    if (index !== selectedIndex) void selectCalendar(index === 0 ? familyId : null);
  }
  function navigate(e: KeyboardEvent, index: number) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      expanded = false;
      trigger.focus();
    } else if (['ArrowDown','ArrowUp','Home','End'].includes(e.key)) {
      e.preventDefault();
      const next = e.key === 'Home' ? 0 : e.key === 'End' ? targets.length - 1
        : (index + (e.key === 'ArrowDown' ? 1 : -1) + targets.length) % targets.length;
      picker.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]')[next]?.focus();
    }
  }

  async function selectCalendar(id: number | null) {
    const version = ++request;
    if (!event && (initialized ? webCalendarId : prefillCalendarId) !== id) onTargetChange();
    initialized = true;
    webCalendarId = id;
    ready = false;
    issue = '';
    tags = [];
    persons = [];
    try {
      const [targetTags, targetPersons] = await Promise.all([listTags(id), listPersons(id)]);
      if (!alive || version !== request) return;
      tags = targetTags;
      persons = targetPersons;
      ready = true;
    } catch (e) {
      if (alive && version === request) issue = e instanceof Error ? e.message : String(e);
    }
  }

  async function init() {
    issue = '';
    ready = false;
    lookupFailed = false;
    if (event) {
      const id = event.source === 'web' ? event.webCalendarId : null;
      if (id === undefined) { issue = 'Der Webkalender dieses Termins ist unbekannt.'; return; }
      await selectCalendar(id);
      return;
    }
    if (desktop) {
      try {
        const id = await defaultFamilyCalendar();
        if (!alive) return;
        familyId = id;
        selecting = true;
      } catch (e) {
        if (alive) { lookupFailed = true; issue = e instanceof Error ? e.message : String(e); }
        return;
      }
    }
    await selectCalendar(familyId);
  }
  onMount(() => {
    void init();
    return () => { alive = false; };
  });
</script>

{#if desktop && (event || (selecting && familyId != null))}
  {#if event}
    <p class="origin">{event.source === 'web' ? 'Familien-Webkalender · dashbohub.de' : 'Lokaler Kalender'}</p>
  {:else}
    <div class="picker" bind:this={picker} on:focusout={e => { if (!picker.contains(e.relatedTarget as Node | null)) expanded = false; }}>
      <span class="sheet-label">Kalender</span>
      <button type="button" class="picker-trigger" bind:this={trigger} {disabled} aria-haspopup="menu" aria-expanded={expanded}
        aria-label={`Kalender: ${targets[selectedIndex]}`} on:click={() => expanded ? expanded = false : openMenu()}
        on:keydown={e => { if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); void openMenu(); } }}>
        {targets[selectedIndex]} <ChevronDown size={16} aria-hidden="true"/>
      </button>
      {#if expanded}
        <div class="picker-menu" role="menu" aria-label="Kalender auswählen">
          {#each targets as target, i}
            <button type="button" role="menuitemradio" aria-checked={selectedIndex === i} tabindex={selectedIndex === i ? 0 : -1}
              on:keydown={e => navigate(e,i)} on:click={() => choose(i)}>
              {target}{#if selectedIndex === i}<Check size={16} aria-hidden="true"/>{/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
{/if}
{#if issue}
  <div class="notice" role="alert">
    <p>{issue}</p>
    <button type="button" on:click={() => lookupFailed ? init() : selectCalendar(webCalendarId)}>Erneut laden</button>
    {#if lookupFailed}<button type="button" on:click={() => { lookupFailed = false; selecting = true; void selectCalendar(null); }}>Lokalen Kalender verwenden</button>{/if}
  </div>
{/if}

<style>
  .picker { position:relative; }
  .picker-trigger,.picker-menu button { display:flex;align-items:center;justify-content:space-between;gap:12px;width:100%;padding:10px 12px;text-align:left;font-size:14px; }
  .picker-trigger { color:inherit;background:#ffffff08;border:1px solid #ffffff26;border-radius:9px;min-height:42px; }
  .picker-menu { position:absolute;z-index:3;inset:auto 0 auto;margin-top:4px;padding:4px;background:#1a1b1d;color:#fafafa;border:1px solid #ffffff26;border-radius:11px;box-shadow:0 6px 20px #0005; }
  .picker-menu button { border-radius:7px; }
  .picker-menu button:hover,.picker-menu button:focus-visible { background:#ffffff13; }
  .picker-menu [aria-checked=true] { color:var(--sheet-light,#fff); }
  .origin { color: #b6c5bf; font-size: 12px; }
  .notice { display: flex; flex-wrap: wrap; gap: .5rem; color: #f3c3a9; font-size: 13px; }
  .notice p { width: 100%; }
  .notice button { text-decoration: underline; }
</style>
