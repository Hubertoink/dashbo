<script lang="ts">
  import SheetIcon from './SheetIcon.svelte';
  export let title: string;
  export let startDate: string;
  export let endDate: string;
  export let startTime: string;
  export let endTime: string;
  export let allDay: boolean;
  export let location: string;
  export let description: string;
  export let recurrence: 'weekly' | 'monthly' | null;
  export let showRepeat = true;
  export let showEndDate = false;
  export let step = 60;
  const repeats = [{ value:null, label:'Keine' },{ value:'weekly', label:'Wöchentlich' },{ value:'monthly', label:'Monatlich' }] as const;
</script>

<label>
  <span class="sheet-label">Titel <span class="required" aria-hidden="true">*</span></span>
  <span class="title-field"><input class="sheet-field" data-sheet-focus required aria-label="Titel" bind:value={title} placeholder="Was ist geplant?" /><SheetIcon name="list" size={17}/></span>
</label>
<div class="date-row">
  <label class="all-day">
    <span>Ganztägig</span>
    <span class="switch-control">
      <input type="checkbox" role="switch" bind:checked={allDay} />
      <span class="track" aria-hidden="true"></span>
    </span>
  </label>
  <label class="date-field">
    <span class="sheet-label">Datum <span class="required" aria-hidden="true">*</span></span>
    <span class="icon-field"><SheetIcon name="calendar" size={18}/><input type="date" class="sheet-field" required aria-label="Datum" bind:value={startDate} /></span>
  </label>
</div>
{#if allDay || showEndDate}
  <label><span class="sheet-label">Enddatum</span>
    <span class="icon-field"><SheetIcon name="calendar" size={18}/><input type="date" class="sheet-field" bind:value={endDate} min={startDate} /></span>
  </label>
{/if}
{#if !allDay}
  <div class="time-row">
    <label><span class="sheet-label">Startzeit <span class="required" aria-hidden="true">*</span></span>
      <span class="icon-field"><SheetIcon name="clock" size={17}/><input type="time" class="sheet-field" required aria-label="Startzeit" {step} bind:value={startTime} /></span>
    </label>
    <label><span class="sheet-label">Endzeit</span>
      <span class="icon-field"><SheetIcon name="clock" size={17}/><input type="time" class="sheet-field" {step} bind:value={endTime} /></span>
    </label>
  </div>
{/if}
{#if showRepeat}
  <fieldset>
    <legend class="sheet-label">Wiederholung</legend>
    <div class="chips">
      {#each repeats as entry}
        <button type="button" aria-pressed={recurrence === entry.value} on:click={() => recurrence = entry.value}>{entry.label}</button>
      {/each}
    </div>
  </fieldset>
{/if}
<label><span class="sheet-label">Ort <small>(optional)</small></span>
  <span class="icon-field"><SheetIcon name="location" size={17}/><input class="sheet-field" aria-label="Ort" bind:value={location} placeholder="Ort hinzufügen" /></span>
</label>
<label><span class="sheet-label">Beschreibung <small>(optional)</small></span>
  <span class="icon-field multiline"><SheetIcon name="description" size={17}/><textarea rows="2" class="sheet-field" aria-label="Beschreibung" bind:value={description} placeholder="Details zum Termin …"></textarea></span>
</label>

<style>
  .switch-control { position: relative; display: inline-flex; }
  .required { color: var(--sheet-light); }
  .title-field { position: relative; display: flex; align-items: center; }
  .title-field :global(svg) { position: absolute; right: 12px; color: #dcdfd99c; pointer-events: none; }
  .title-field .sheet-field { padding-right: 38px; }
  .time-row,.date-row { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 14px; }
  .date-row { grid-template-columns: minmax(0,.84fr) minmax(0,1.16fr); align-items: center; }
  .date-field { padding-left: 15px; border-left: 1px solid #ffffff24; }
  .all-day { position: relative; display: inline-flex; align-items: center; gap: 9px; min-height: 44px; cursor: pointer; font-size: 14px; font-weight: 530; }
  .all-day input { position: absolute; width: 43px; height: 26px; margin: 0; opacity: 0; cursor: pointer; }
  .track { pointer-events: none; display: grid; align-items: center; width: 44px; height: 26px; flex: none; padding: 2px; border: 1px solid #ffffff3b; border-radius: 20px; background: #ffffff21; transition: background .16s; }
  .track::after { content: ''; width: 20px; height: 20px; border-radius: 50%; background: #f3f5ef; box-shadow: 0 1px 3px #0005; transition: transform .16s; }
  .all-day input:checked + .track { background: var(--sheet-accent); border-color: var(--sheet-light); }
  .all-day input:checked + .track::after { transform: translateX(17px); background: var(--sheet-ink); }
  .all-day input:focus-visible + .track { outline: 2px solid var(--sheet-light); outline-offset: 3px; }
  .icon-field { position: relative; display: flex; align-items: center; min-width: 0; }
  .icon-field :global(svg) { position: absolute; left: 12px; color: #dcdfd9ad; pointer-events: none; }
  .icon-field .sheet-field { padding-left: 38px; }
  .icon-field input::-webkit-calendar-picker-indicator { position: absolute; left: 8px; width: 24px; opacity: 0; cursor: pointer; }
  .multiline :global(svg) { top: 12px; }
  .multiline textarea { min-height: 60px; }
  small { font-size: inherit; font-weight: 400; color: #d3d5d0aa; }
  .chips { display: grid; grid-template-columns: repeat(3,minmax(0,1fr)); gap: 9px; }
  .chips button { min-height: 39px; padding: 4px; border: 1px solid #ffffff28; border-radius: var(--dialog-control-radius); color: #e6e8e4; background: #ffffff0a; font-size: 13px; font-weight: 530; }
  .chips button[aria-pressed=true] { border-color: color-mix(in srgb,var(--sheet-light) 68%,transparent); background: color-mix(in srgb,var(--sheet-accent) 19%,transparent); color: var(--sheet-light); }
  @media(min-width:601px) {
    .date-row { grid-template-columns: minmax(0,.64fr) minmax(0,1.36fr); }
    .date-field { padding-left: 18px; }
  }
  @media(max-width:350px) { .date-row {grid-template-columns: minmax(0,.8fr) minmax(0,1.2fr); gap: 5px;} .date-field {padding-left: 8px;} .time-row,.chips {gap: 6px;} }
  @media(prefers-reduced-motion: reduce) { .track,.track::after { transition: none; } }
</style>
