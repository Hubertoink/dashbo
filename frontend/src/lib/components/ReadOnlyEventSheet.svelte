<script lang="ts">
  import type { EventDto } from '$lib/api';
  import SideSheet from './SideSheet.svelte';
  export let event: EventDto;
  export let onClose: () => void;
  function format(date: string) {
    return new Date(date).toLocaleString('de-DE', event.allDay ? {dateStyle:'long'} : {dateStyle:'long', timeStyle:'short'});
  }
</script>
<SideSheet title={event.title} {onClose}>
  <dl class="space-y-4">
    <div><dt class="sheet-label">{event.allDay ? 'Ganztägig' : 'Beginn'}</dt><dd>{format(event.startAt)}</dd></div>
    {#if event.endAt && event.endAt !== event.startAt}<div><dt class="sheet-label">Ende</dt><dd>{format(event.endAt)}</dd></div>{/if}
    {#if event.location}<div><dt class="sheet-label">Ort</dt><dd>{event.location}</dd></div>{/if}
    {#if event.description}<div><dt class="sheet-label">Beschreibung</dt><dd class="whitespace-pre-wrap">{event.description}</dd></div>{/if}
    {#if event.source === 'outlook'}<div><dt class="sheet-label">Kalender</dt><dd>Outlook</dd></div>{/if}
  </dl>
</SideSheet>
