<script lang="ts">
  import { eventColor, type EventDto, type TagColorKey } from '$lib/api';
  import { daysForMonthGrid, sameDay, startOfDay } from '$lib/date';

  export let year: number;
  export let now: Date;
  export let events: EventDto[];
  export let dotBg: Record<TagColorKey, string>;
  export let onSelect: (date: Date) => void;

  const monthLabel = new Intl.DateTimeFormat('de-DE', {month:'long'});
  const dateLabel = new Intl.DateTimeFormat('de-DE', {dateStyle:'full'});
  const weekdays = ['Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa', 'So'];
  $: months = Array.from({length:12}, (_, index) => {
    const first = new Date(year, index, 1);
    return {first, name:monthLabel.format(first), days:daysForMonthGrid(first).filter(day => day.getMonth() === index)};
  });

  function indexEvents(items: EventDto[], year: number) {
    const byDay = new Map<number, {count:number; colors:Set<string>}>();
    const from = +new Date(year, 0, 1), until = +new Date(year + 1, 0, 1);
    for (const event of items) {
      const start = Date.parse(event.startAt);
      const end = Math.max(start + 1, event.endAt ? Date.parse(event.endAt) : start + 1);
      const day = startOfDay(new Date(Math.max(start, from)));
      const color = eventColor(event) ?? '';
      while (+day < Math.min(end, until)) {
        const key = +day;
        const marks = byDay.get(key) ?? {count:0, colors:new Set<string>()};
        marks.count++;
        marks.colors.add(color);
        byDay.set(key, marks);
        day.setDate(day.getDate() + 1);
      }
    }
    return byDay;
  }
  $: byDay = indexEvents(events, year);
</script>

<div class="months" aria-label={'Monate ' + year}>
  {#each months as month (+month.first)}
    <div class="month" class:current={month.first.getMonth() === now.getMonth() && year === now.getFullYear()}>
      <button class="month-name" title={'Erste Woche im ' + month.name + ' öffnen'} on:click={()=>onSelect(month.first)}>{month.name}</button>
      <div class="grid-days">
        {#each weekdays as weekday}<span class="weekday" aria-hidden="true">{weekday}</span>{/each}
        {#each month.days as day (+day)}
          {@const marks = byDay.get(+day)}
          {@const label = dateLabel.format(day) + (marks ? ' · ' + marks.count + (marks.count === 1 ? ' Termin' : ' Termine') : '')}
          <button class="day" class:occupied={marks} style:grid-column-start={day.getDate() === 1 ? (day.getDay()+6)%7 + 1 : undefined}
            aria-label={label} title={label} aria-current={sameDay(day, now) ? 'date' : undefined} on:click={()=>onSelect(day)}>
            {#if marks}
              <span class="colors" aria-hidden="true">
                {#each Array.from(marks.colors) as color}
                  <i class={dotBg[color as TagColorKey] ?? 'unassigned'} style:background-color={color.startsWith('#') ? color : undefined}></i>
                {/each}
              </span>
            {/if}
            {day.getDate()}
          </button>
        {/each}
      </div>
    </div>
  {/each}
</div>

<style>
  .months {display:grid;grid-template-columns:repeat(6,minmax(0,1fr));gap:20px 2vw;max-height:54dvh;overflow-y:auto;overscroll-behavior-y:contain;}
  .month {min-width:0;border-top:1px solid color-mix(in srgb,currentColor 30%,transparent);}
  .month.current {border-color:currentColor;}
  .month-name {display:block;width:100%;text-align:left;padding:8px 0;font-size:clamp(16px,1.5vw,22px);font-weight:400;}
  .grid-days {display:grid;grid-template-columns:repeat(7,minmax(0,1fr));gap:2px;}
  .weekday {text-align:center;font-size:10px;text-transform:uppercase;letter-spacing:.04em;color:var(--week-muted);}
  .day {position:relative;isolation:isolate;min-width:0;min-height:22px;text-align:center;font-size:12px;line-height:1;}
  .day[aria-current="date"] {box-shadow:inset 0 0 0 1px currentColor;}
  .occupied {font-weight:650;}
  .colors {position:absolute;inset:0;z-index:-1;display:flex;pointer-events:none;mask-image:linear-gradient(to top,#000 3px,#0004 3px);}
  .colors i {flex:1;}
  .colors .unassigned {background-color:#ccc;}
  button:hover {background-color:color-mix(in srgb,currentColor 12%,transparent);}
  button:focus-visible {outline:2px solid currentColor;outline-offset:-2px;}
  @media(max-width:1050px){.months {grid-template-columns:repeat(4,minmax(0,1fr));}}
  @media(max-width:760px){.months {grid-template-columns:repeat(3,minmax(0,1fr));}}
  @media(max-width:600px){.months {grid-template-columns:repeat(2,minmax(0,1fr));column-gap:12px;}.day {min-height:26px;}}
</style>
