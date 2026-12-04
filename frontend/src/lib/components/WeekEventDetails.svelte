<script lang="ts">
  import MapPin from '@lucide/svelte/icons/map-pin';
  import type { EventDto } from '$lib/api';
  export let event: EventDto;
  $: people = event.persons?.length ? event.persons : event.person ? [event.person] : [];
  $: names = people.map(person => person.name).join(', ');
</script>

<span class="event-info">
  <span>{event.title}{#if names} <span class="people">({names})</span>{/if}</span>
  {#if event.location}<small class="place"><MapPin size={12} aria-hidden="true"/>{event.location}</small>{/if}
</span>

<style>
  .event-info {display:grid;min-width:0;gap:3px;overflow-wrap:anywhere;}
  .people,.place {font-size:.8em;font-weight:400;color:var(--week-muted,#ffffffad);}
  .people {margin-inline-start:.3em;color:var(--week-person,var(--dashbo-accent-light));}
  .place {display:flex;align-items:baseline;gap:4px;}
  .place :global(svg) {flex:none;align-self:flex-start;margin-top:1px;}
</style>
