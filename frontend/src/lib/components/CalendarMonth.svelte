<script context="module" lang="ts">
  export type DashboardSuggestionDto = {
    suggestionKey: string;
    title: string;
    description?: string | null;
    location?: string | null;
    date: Date;
    allDay: boolean;
    startTime?: string; // HH:MM (local)
    endTime?: string; // HH:MM (local)
    webCalendarId?: number;
    tag?: import('$lib/api').EventDto['tag'];
    person?: import('$lib/api').EventDto['person'];
    persons?: import('$lib/api').EventDto['persons'];
  };
</script>

<script lang="ts">
  import { daysForMonthGrid, sameDay } from '$lib/date';
  import type { EventDto, HolidayDto, TagColorKey } from '$lib/api';
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';

  export let monthAnchor: Date;
  export let selected: Date;
  export let onSelect: (d: Date) => void;
  export let events: EventDto[] = [];
  export let holidays: HolidayDto[] = [];
  export let suggestions: DashboardSuggestionDto[] = [];
  export let onMonthChange: ((delta: number) => void) | null = null;
  export let onJumpToToday: () => void;
  export let viewMode: 'month' | 'week' = 'month';
  export let onSetViewMode: (m: 'month' | 'week') => void;
  export let now: Date;
  let switchedView = false;

  function switchView(mode: 'month' | 'week') {
    if (mode === viewMode) return;
    switchedView = true;
    onSetViewMode(mode);
  }

  const dotBg: Record<TagColorKey, string> = {
    fuchsia: 'bg-fuchsia-500',
    cyan: 'bg-cyan-400',
    emerald: 'bg-emerald-400',
    amber: 'bg-amber-400',
    rose: 'bg-rose-400',
    violet: 'bg-violet-400',
    sky: 'bg-sky-400',
    lime: 'bg-lime-400'
  };

  const pillBg: Record<TagColorKey, string> = {
    fuchsia: 'bg-fuchsia-500/30',
    cyan: 'bg-cyan-400/30',
    emerald: 'bg-emerald-400/30',
    amber: 'bg-amber-400/30',
    rose: 'bg-rose-400/30',
    violet: 'bg-violet-400/30',
    sky: 'bg-sky-400/30',
    lime: 'bg-lime-400/30'
  };

  const pillHex: Record<TagColorKey, string> = {
    fuchsia: '#d946ef',
    cyan: '#22d3ee',
    emerald: '#34d399',
    amber: '#fbbf24',
    rose: '#fb7185',
    violet: '#a78bfa',
    sky: '#38bdf8',
    lime: '#a3e635'
  };

  const hexRe = /^#[0-9a-fA-F]{6}$/;
  function isHexColor(value: unknown): value is string {
    return typeof value === 'string' && hexRe.test(value);
  }

  function isTagColorKey(value: unknown): value is TagColorKey {
    return typeof value === 'string' && value in dotBg;
  }

  function dateKey(d: Date) {
    return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
  }

  function startOfLocalDay(d: Date) {
    const x = new Date(d);
    x.setHours(0, 0, 0, 0);
    return x;
  }

  function addLocalDays(d: Date, daysToAdd: number) {
    const x = new Date(d);
    x.setDate(x.getDate() + daysToAdd);
    return x;
  }

  type WeekSegment = {
    key: string;
    startCol: number; // 1..7
    endCol: number; // 1..7
    colorClass: string;
    colorStyle?: string;
    title: string;
    isStart: boolean;
    isEnd: boolean;
    isOutlook: boolean;
  };

  function yyyymmddLocal(d: Date) {
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
  }

  function isMultiDay(e: EventDto) {
    if (!e.endAt) return false;
    const s = new Date(e.startAt);
    const end = new Date(e.endAt);
    return yyyymmddLocal(s) !== yyyymmddLocal(end);
  }

  function eventColor(event: EventDto) {
    return event.tag?.color ?? event.persons?.[0]?.color ?? event.person?.color;
  }

  $: eventsByDay = new Map(days.map(d => {
    const start = startOfLocalDay(d);
    const end = addLocalDays(start, 1);
    return [dateKey(d), events.filter(e => !isMultiDay(e) && new Date(e.startAt) >= start && new Date(e.startAt) < end)
      .sort((a,b) => Number(b.allDay) - Number(a.allDay) || Date.parse(a.startAt) - Date.parse(b.startAt))];
  }));

  let holidaysByDay: Map<string, HolidayDto[]> = new Map();
  $: {
    const m = new Map<string, HolidayDto[]>();
    for (const h of holidays) {
      const d = new Date(`${h.date}T00:00:00`);
      const k = dateKey(d);
      const arr = m.get(k) ?? [];
      arr.push(h);
      m.set(k, arr);
    }
    holidaysByDay = m;
  }

  let suggestionsByDay: Map<string, DashboardSuggestionDto[]> = new Map();
  $: {
    const m = new Map<string, DashboardSuggestionDto[]>();
    for (const s of suggestions) {
      const k = dateKey(s.date);
      const arr = m.get(k) ?? [];
      arr.push(s);
      m.set(k, arr);
    }
    suggestionsByDay = m;
  }

  const weekdays = ['Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa', 'So'];
  const dateLabel = new Intl.DateTimeFormat('de-DE', {dateStyle:'full'});
  const monthLabel = new Intl.DateTimeFormat('de-DE', {month:'long',year:'numeric'});
  const weekLabel = new Intl.DateTimeFormat('de-DE', {day:'numeric', month:'short',year:'numeric'});
  const timeLabel = new Intl.DateTimeFormat('de-DE', {hour:'2-digit', minute:'2-digit'});

  function monthDays(anchor: Date) {
    const all = daysForMonthGrid(anchor);
    const last = new Date(anchor.getFullYear(), anchor.getMonth() + 1, 0).getDate();
    const first = (new Date(anchor.getFullYear(), anchor.getMonth(), 1).getDay() + 6) % 7;
    return all.slice(0, Math.ceil((first + last) / 7) * 7);
  }

  $: monday = addLocalDays(selected, -((selected.getDay() + 6) % 7));
  $: days = viewMode === 'month' ? monthDays(monthAnchor) : weekdays.map((_, i) => addLocalDays(monday, i));
  $: weeks = Array.from({length: days.length / 7}, (_, i) => days.slice(i * 7, i * 7 + 7));
  $: period = viewMode === 'month' ? monthLabel.format(monthAnchor) : weekLabel.formatRange(monday, addLocalDays(monday,6));

  function changePeriod(delta: number) {
    if (viewMode === 'week') onSelect(addLocalDays(selected, delta * 7));
    else onMonthChange?.(delta);
  }

  $: weekSegments = (() => {
    const out: WeekSegment[][][] = [];

    const spanning = events
      .filter((e) => isMultiDay(e))
      .slice()
      .sort((a, b) => new Date(a.startAt).getTime() - new Date(b.startAt).getTime());

    for (const weekDays of weeks) {
      const weekStart = startOfLocalDay(weekDays[0] ?? new Date());
      const weekEnd = startOfLocalDay(weekDays[6] ?? weekStart);
      const segments: WeekSegment[] = [];

      for (const e of spanning) {
        const p0 = (e.persons && e.persons.length > 0 ? e.persons[0] : e.person) ?? null;
        const s = startOfLocalDay(new Date(e.startAt));
        const end = e.endAt ? startOfLocalDay(new Date(e.endAt)) : s;
        if (end < weekStart || s > weekEnd) continue;

        const segStart = s < weekStart ? weekStart : s;
        const segEnd = end > weekEnd ? weekEnd : end;

        const startIdx = Math.max(0, weekDays.findIndex((d) => sameDay(d, segStart)));
        const endIdx = Math.max(0, weekDays.findIndex((d) => sameDay(d, segEnd)));

        const startCol = startIdx + 1;
        const endCol = endIdx + 1;
        const colorClass = e.tag
          ? isHexColor(e.tag.color)
            ? ''
            : pillBg[e.tag.color as TagColorKey] ?? 'bg-white/20'
          : p0
            ? pillBg[p0.color as TagColorKey] ?? 'bg-white/20'
            : 'bg-white/20';
        const colorStyle = e.tag && isHexColor(e.tag.color) ? `background-color: ${e.tag.color}66;` : undefined;
        const key = e.occurrenceId ?? `${e.id}:${e.startAt}`;
        const isStart = sameDay(segStart, s);
        const isEnd = sameDay(segEnd, end);

        segments.push({ key, startCol, endCol, colorClass, colorStyle, title: e.title, isStart, isEnd, isOutlook: e.source === 'outlook' });
      }

      // Greedy lane assignment (max 2 lanes) to avoid overlaps in the same week
      segments.sort((a, b) => a.startCol - b.startCol || a.endCol - b.endCol);
      const lanes: WeekSegment[][] = [[], []];
      for (const seg of segments) {
        let placed = false;
        for (let li = 0; li < lanes.length; li++) {
          const lane = lanes[li];
          const last = lane[lane.length - 1];
          if (!last || seg.startCol > last.endCol) {
            lane.push(seg);
            placed = true;
            break;
          }
        }
        if (!placed) {
          // drop if we already used both lanes
        }
      }

      out.push(lanes);
    }

    return out;
  })();

</script>

<section class="calendar" aria-label="Kalender" class:weekly={viewMode === 'week'} class:switched={switchedView}>
  <header class="calendar-head">
    <div class="period">
      <button type="button" aria-label={viewMode === 'month' ? 'Vorheriger Monat' : 'Vorherige Woche'} on:click={() => changePeriod(-1)}><ChevronLeft size={20}/></button>
      <h2>{period}</h2>
      <button type="button" aria-label={viewMode === 'month' ? 'Nächster Monat' : 'Nächste Woche'} on:click={() => changePeriod(1)}><ChevronRight size={20}/></button>
    </div>
    <div class="calendar-controls">
      <button type="button" class="today-button" on:click={onJumpToToday}>Heute</button>
      <div class="switch" role="group" aria-label="Kalenderansicht">
        <button type="button" aria-pressed={viewMode === 'month'} on:click={() => switchView('month')}>Monat</button>
        <button type="button" aria-pressed={viewMode === 'week'} on:click={() => switchView('week')}>Woche</button>
      </div>
    </div>
  </header>
  <div class="calendar-scroll">
    <div class="calendar-body">
      <div class="weekdays">{#each weekdays as name}<span>{name}</span>{/each}</div>
      <div class="weeks" style:grid-template-rows={weekSegments.map(lanes => 'minmax(' + (60 + lanes.filter(lane => lane.length).length * 18) + 'px,1fr)').join(' ')}>
        {#each weeks as week, wi}
          <div class="week-row">
            <div class="days">
              {#each week as d}
                {@const key = dateKey(d)}
                {@const today = sameDay(d,now)}
                {@const entries = eventsByDay.get(key) ?? []}
                {@const offDays = holidaysByDay.get(key) ?? []}
                {@const proposed = suggestionsByDay.get(key) ?? []}
                {@const maxEvents = viewMode === 'week' ? 8 : Math.max(0, 2 - offDays.length)}
                {@const more = Math.max(0, entries.length - maxEvents)}
                <button type="button" class="day" class:outside={d.getMonth() !== monthAnchor.getMonth() && viewMode === 'month'}
                  aria-label={dateLabel.format(d)} aria-current={today ? 'date' : undefined} aria-pressed={sameDay(d,selected)}
                  on:click={() => onSelect(new Date(d))}>
                  <span class="number">{d.getDate()}{#if today}<i aria-hidden="true"></i>{/if}{#if more}<small>+{more}</small>{/if}</span>
                  {#each offDays as h}<span class="badge holiday" title={h.title}>{h.title}</span>{/each}
                  {#each entries.slice(0,maxEvents) as e}
                    {@const color = eventColor(e)}
                    {@const pill = isHexColor(color) ? color : isTagColorKey(color) ? pillHex[color] : undefined}
                    <span class="badge event" class:tinted={pill} style:--pill={pill} title={e.title}><i class={isTagColorKey(color) ? dotBg[color] : ''} style:background-color={isHexColor(color) ? color : undefined}></i><span>
                      {#if viewMode === 'week' && !e.allDay}<small>{timeLabel.format(new Date(e.startAt))}</small>{/if}{e.title}
                    </span></span>
                  {/each}
                  {#each proposed.slice(0,viewMode === 'week' ? 6 : 1) as sg}<span class="badge proposal" title={sg.title}>{sg.title}</span>{/each}
                </button>
              {/each}
            </div>
            {#each weekSegments[wi] ?? [] as lane}
              {#if lane.length}
                <div class="lanes" aria-hidden="true">{#each lane as seg (seg.key)}
                  <span class={'lane ' + seg.colorClass} style={'grid-column:'+seg.startCol+' / '+(seg.endCol+1)+';'+(seg.colorStyle ?? '')} title={seg.title}>{seg.title}</span>
                {/each}</div>
              {/if}
            {/each}
          </div>
        {/each}
      </div>
    </div>
  </div>
</section>
<style>
  .calendar {height:100%; min-height:0; display:flex; flex-direction:column;}
  .calendar-head,.period,.calendar-controls,.switch {display:flex; align-items:center;}
  .calendar-head {justify-content:space-between; flex-wrap:wrap; column-gap:8px;}
  .period,.calendar-controls {min-width:0;}
  h2 {margin:0; font-size:clamp(1.05rem,2vw,2rem); font-weight:550; letter-spacing:-.04em; line-height:1.12;}
  .calendar-head button {min-width:60px; min-height:60px; display:grid;place-items:center; border-radius:12px; font-size:.88rem;}
  .calendar-head button:hover {background:var(--hub-hover);}
  .calendar-controls {--control-height:36px;min-height:60px;}
  .calendar-controls button {position:relative;min-height:var(--control-height);border-radius:10px;}
  .calendar-controls button::before {content:'';position:absolute;inset:-12px 0;}
  .switch {position:relative;isolation:isolate;display:grid;grid-template-columns:repeat(2,1fr);}
  .switch::before,.switch::after {content:"";position:absolute;inset:0;height:var(--control-height);border-radius:10px;pointer-events:none;z-index:-1;}
  .switch::before {background:var(--hub-hover);box-shadow:inset 0 0 0 1px var(--hub-line);}
  .switch::after {top:2px;left:2px;width:calc(50% - 2px);height:calc(var(--control-height) - 4px);border-radius:8px;background:var(--hub-active);box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--hub-highlight) 35%,transparent);}
  .weekly .switch::after {transform:translateX(100%);}
  .switch button {padding:0 15px;}
  .calendar-head .switch button:hover {background:transparent;color:var(--hub-highlight);}
  .switch button[aria-pressed=true] {font-weight:650;}
  .today-button {margin-right:4px;}
  .calendar-scroll {min-height:0; flex:1; overflow:auto; overscroll-behavior:contain; scrollbar-width:thin;}
  .calendar-body {min-width:420px; min-height:100%; height:100%; display:flex; flex-direction:column;}
  .weekdays,.days,.lanes {display:grid;grid-template-columns:repeat(7,minmax(0,1fr));}
  .weekdays {padding:7px 0 10px; text-align:center; text-transform:uppercase; font-weight:650; letter-spacing:.12em; font-size:.65rem; color:var(--hub-muted);}
  .weeks {display:grid; flex:1;border:1px solid var(--hub-line);border-radius:10px;overflow:clip;transform-origin:50% 12%;}
  .week-row {position:relative;min-height:0;display:flex;flex-direction:column;}
  .week-row + .week-row {border-top:1px solid var(--hub-line);}
  .days {background:linear-gradient(to right,transparent calc(100% - 1px),color-mix(in srgb,var(--hub-line) 55%,transparent) 0) 0 0 / calc(100% / 7) 100%;}
  .days {flex:1;min-height:0;}
  .day {position:relative;min-width:0;display:flex; flex-direction:column; align-items:flex-start; text-align:left; gap:3px; padding:clamp(5px,.7vw,12px); border-radius:10px; overflow:hidden; font-weight:500; touch-action:manipulation;}
  .calendar:not(.weekly) .day {align-items:center;}
  .day.outside {color:var(--hub-muted);}
  .day:hover {background:var(--hub-hover);}
  .day[aria-pressed=true] {background:var(--hub-active); box-shadow:inset 0 0 0 1px var(--hub-highlight);}
  .day:focus-visible {outline-offset:-3px;}
  .number {font-size:clamp(.96rem,1.3vw,1.35rem);font-variant-numeric:tabular-nums;display:flex;gap:6px;align-items:center;line-height:1.15;}
  .number i {height:6px;width:6px;background:var(--hub-highlight);border-radius:50%;}
  .number small {color:var(--hub-muted);font-size:.64rem;}
  .badge,.lane {max-width:100%;font-size:clamp(.72rem,.88vw,.9rem);font-weight:500;line-height:1.4;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;}
  .badge {flex-shrink:0;}
  .event {display:flex;align-items:baseline;gap:5px;}
  .event i {width:5px;height:5px;border-radius:50%;flex:none;align-self:center;}
  .event i:not([class]),.event i[class=''] {background:var(--hub-highlight);}
  .event span {text-overflow:ellipsis;overflow:hidden;}
  .holiday,.proposal {border-radius:5px;padding:0 5px;background:var(--hub-hover);}
  .proposal {border:1px dashed var(--hub-line);}
  /* Month view: entries and holidays render as compact pills, tinted with the tag/person colour. */
  .calendar:not(.weekly) :is(.event,.holiday) {display:block;max-width:calc(100% - 4px);padding:1px 10px;border-radius:999px;font-size:clamp(.66rem,.78vw,.8rem);line-height:1.45;background:var(--hub-hover);border:1px solid var(--hub-line);}
  .calendar:not(.weekly) .event.tinted {background:color-mix(in srgb,var(--pill) 34%,transparent);border-color:color-mix(in srgb,var(--pill) 55%,transparent);}
  .calendar:not(.weekly) .event i {display:none;}
  .calendar:not(.weekly) .proposal {border-radius:999px;padding:1px 10px;}
  .lanes {pointer-events:none;position:relative;margin-top:-1px;}
  .lane {margin:0 3px 1px;padding:0 5px;border-radius:4px;}
  .weekly .week-row {min-height:180px;}
  .weekly .day {gap:10px;}
  .weekly .number {font-size:clamp(1.35rem,2.4vw,2.5rem);margin-bottom:4px;}
  .weekly .event {width:100%;border-top:1px solid var(--hub-line);padding-top:7px;}
  .weekly .event span {overflow-wrap:anywhere;}
  .weekly .event {white-space:normal;}
  .weekly .event small {display:block;color:var(--hub-muted);font-variant-numeric:tabular-nums;}
  @media(prefers-reduced-motion:no-preference) {
    .switch::after {transition:transform 200ms cubic-bezier(.2,.8,.25,1);}
    .switched.weekly .weeks {animation:week-in 220ms cubic-bezier(.2,.8,.25,1);}
    .switched:not(.weekly) .weeks {animation:month-in 220ms cubic-bezier(.2,.8,.25,1);}
  }
  @keyframes week-in {from {opacity:.4;transform:scale(.985);} to {opacity:1;transform:none;}}
  @keyframes month-in {from {opacity:.4;transform:scale(.995);} to {opacity:1;transform:none;}}
  @media(max-width:620px){.calendar-head {justify-content:center;} .period {justify-content:center;flex:1 1 100%;} .calendar-controls {justify-content:center;} }
</style>
