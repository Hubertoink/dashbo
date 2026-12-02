<script lang="ts">
  import { onMount } from 'svelte';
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
    <label>
      <span class="sheet-label">Kalender</span>
      <select class="sheet-field" {disabled} value={webCalendarId == null ? 'local' : 'web'}
        on:change={e => selectCalendar(e.currentTarget.value === 'web' ? familyId : null)}>
        <option value="web">Familien-Webkalender · dashbohub.de</option>
        <option value="local">Lokaler Kalender</option>
      </select>
    </label>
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
  .origin { color: #b6c5bf; font-size: 12px; }
  .notice { display: flex; flex-wrap: wrap; gap: .5rem; color: #f3c3a9; font-size: 13px; }
  .notice p { width: 100%; }
  .notice button { text-decoration: underline; }
</style>
