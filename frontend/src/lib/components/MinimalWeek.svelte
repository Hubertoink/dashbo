<script lang="ts">
  import { weekWheelSwipe } from '$lib/weekWheelSwipe';
  import { onMount, setContext, tick } from 'svelte';
  import { cubicInOut } from 'svelte/easing';
  import { fly } from 'svelte/transition';
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import CalendarClock from '@lucide/svelte/icons/calendar-clock';
  import CalendarDays from '@lucide/svelte/icons/calendar-days';
  import Columns3 from '@lucide/svelte/icons/columns-3';
  import MinimalMonths from './MinimalMonths.svelte';
  import Lightbulb from '@lucide/svelte/icons/lightbulb';
  import ListTodo from '@lucide/svelte/icons/list-todo';
  import WeekEventDetails from './WeekEventDetails.svelte';
  import Music2 from '@lucide/svelte/icons/music-2';
  import Plus from '@lucide/svelte/icons/plus';
  import Settings from '@lucide/svelte/icons/settings';
  import { eventColor, fetchTodos, type EventDto, type HolidayDto, type TagColorKey, type TodoItemDto } from '$lib/api';
  import { plannerTaskDate } from '$lib/taskSources';
  import TodoModal from './TodoModal.svelte';
  import { formatGermanDayLabel, sameDay, startOfDay } from '$lib/date';
  import { toDateInputValue } from '$lib/planner/quickAdd';
  import SideSheet from './SideSheet.svelte';
  import MusoLauncher from './MusoLauncher.svelte';
  import { isDesktop } from '$lib/desktop';
  import { headerBackdrops, type PhotoSample } from '$lib/backgroundPhoto';

  export let tone: 'light' | 'dark';
  export let photo: PhotoSample | null;
  export let overlayLeft: number;
  export let overlayRight: number;
  export let now: Date;
  export let selectedDate: Date;
  export let events: EventDto[];
  export let holidays: HolidayDto[];
  export let dotBg: Record<TagColorKey,string>;
  export let todoEnabled: boolean;
  export let musicEnabled: boolean;
  export let hueEnabled: boolean;
  export let calendarView: 'week' | 'months';
  export let onSelect: (date:Date, view?: 'week' | 'months') => void;
  export let onCreate: () => void;
  export let onEdit: (event:EventDto) => void;
  export let onHue: () => void;
  export let onPlanner: () => void;
  setContext('minimalSheet', true);

  let width = 0, height = 0, headerHeight = 0;
  let header: HTMLElement;
  $: headerShades = photo && width && height && headerHeight && header
    ? headerBackdrops(photo, width, height, header.offsetTop + headerHeight, overlayLeft, overlayRight)
    : null;

  let sheet: 'day'|'tasks'|'weather'|null = null;
  let band: HTMLElement;
  let calendarWindow: HTMLElement;
  let heightAnimation: Animation | undefined;
  let motion: 'left' | 'right' | 'up' | 'down' | null = null;
  const slideDuration = 340;
  let animation: Animation | null = null;
  let queued: Date | null = null;
  let tasks: TodoItemDto[] = [];
  let editingTask: TodoItemDto | null = null;
  let mounted = false;
  let compact = false;
  let taskRequest = 0;
  async function loadTasks(enabled:boolean) {
    const request = ++taskRequest;
    if (!enabled) {tasks=[];return;}
    try {
      const result = await fetchTodos();
      if (request === taskRequest) tasks = result.items.filter(item=>!item.completed);
    } catch { /* The full task list reports provider errors; keep the last successful week. */ }
  }
  $: if (mounted) void loadTasks(todoEnabled);
  onMount(()=>{
    mounted=true;
    const media = matchMedia('(max-width:900px)');
    const resize = () => { compact = media.matches; };
    resize();
    media.addEventListener('change', resize);
    const refresh=()=>void loadTasks(todoEnabled);
    window.addEventListener('todos-changed',refresh);
    const timer=setInterval(refresh,60_000);
    return ()=>{mounted=false;media.removeEventListener('change', resize);animation?.cancel();heightAnimation?.cancel();++taskRequest;clearInterval(timer);window.removeEventListener('todos-changed',refresh);};
  });
  const dateLabel = new Intl.DateTimeFormat('de-DE',{weekday:'long',day:'numeric',month:'long'});
  const clock = new Intl.DateTimeFormat('de-DE',{hour:'2-digit',minute:'2-digit'});
  function offset(date:Date, days:number) { return new Date(date.getFullYear(),date.getMonth(),date.getDate()+days); }
  $: monday = offset(selectedDate,-((selectedDate.getDay()+6)%7));
  $: daysInRange = Array.from({length:compact ? 21 : 7},(_,i) => {
    const date=offset(monday,compact ? i - 7 : i), end=offset(date,1).getTime();
    const entries=events.filter(e => Date.parse(e.startAt)<end && (Date.parse(e.startAt)>=+date || (e.endAt && Date.parse(e.endAt)>+date)))
      .sort((a,b)=>Number(b.allDay)-Number(a.allDay) || Date.parse(a.startAt)-Date.parse(b.startAt));
    const dayTasks=tasks.filter(item=>{
      const scheduled=plannerTaskDate(item);
      return scheduled && sameDay(new Date(scheduled),date);
    });
    return {date,entries,tasks:dayTasks,holidays:holidays.filter(h=>h.date===toDateInputValue(date))};
  });
  $: week = compact ? daysInRange.slice(7,14) : daysInRange;
  $: selected = week.find(day=>sameDay(day.date,selectedDate))!;
  $: weekDistance=Math.round((+monday - +offset(now,-((now.getDay()+6)%7)))/604800000);
  $: weekLabel=weekDistance===0?'Diese Woche':weekDistance===1?'Nächste Woche':weekDistance===-1?'Letzte Woche':
    monday.toLocaleDateString('de-DE',{day:'numeric',month:'short'})+' – '+week[6].date.toLocaleDateString('de-DE',{day:'numeric',month:'short'});
  let departing: typeof week | null = null;
  let forward = true;
  $: pages = compact ? [daysInRange] : departing ? (forward ? [departing, week] : [week, departing]) : [week];

  function revealDay(node: HTMLElement, date: Date) {
    let timer: ReturnType<typeof setTimeout>;
    let touching = false;
    let active = true;
    async function update(value: Date) {
      await tick();
      if (!active || !compact) return;
      const day = node.querySelector<HTMLElement>('[data-date="' + toDateInputValue(value) + '"]');
      if (day) node.scrollLeft = day.offsetLeft;
    }
    function settle() {
      if (!compact || touching || !active || node.closest('[inert]')) return;
      const columns = Array.from(node.querySelectorAll<HTMLElement>('article'));
      if (!columns.length) return;
      const left = node.scrollLeft;
      const first = columns.reduce((a,b) => Math.abs(a.offsetLeft-left) <= Math.abs(b.offsetLeft-left) ? a : b);
      node.style.removeProperty('scroll-snap-type');
      if (Math.abs(left - first.offsetLeft) > 1) {
        const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
        node.scrollTo({left:first.offsetLeft, behavior:reduced ? 'instant' : 'smooth'});
        return;
      }
      const date = new Date(first.dataset.date + 'T00:00:00');
      if (!week.some(day => sameDay(day.date,date))) onSelect(date);
    }
    function schedule() {
      clearTimeout(timer);
      timer = setTimeout(settle, 160);
    }
    function touchStart() { touching = true; clearTimeout(timer); node.style.removeProperty('scroll-snap-type'); }
    function touchEnd(e: TouchEvent) { touching = !!e.touches.length; schedule(); }
    node.addEventListener('scroll', schedule, {passive:true});
    node.addEventListener('touchstart', touchStart, {passive:true});
    node.addEventListener('touchend', touchEnd, {passive:true});
    node.addEventListener('touchcancel', touchEnd, {passive:true});
    void update(date);
    return { update, destroy() {
      active = false;
      clearTimeout(timer);
      node.removeEventListener('scroll', schedule);
      node.removeEventListener('touchstart', touchStart);
      node.removeEventListener('touchend', touchEnd);
      node.removeEventListener('touchcancel', touchEnd);
    }};
  }

  async function navigate(date: Date) {
    if (compact) { onSelect(date); return; }
    if (departing) {
      queued = date;
      return;
    }
    if (week.some(day => sameDay(day.date, date)) || matchMedia('(prefers-reduced-motion: reduce)').matches) {
      onSelect(date);
      return;
    }

    forward = date > selectedDate;
    departing = week;
    onSelect(date);
    await tick();
    if (!mounted || !departing || !band) return;
    const shifted = 'translateX(calc(-100% - var(--week-gap)))';
    animation = band.animate(
      forward ? [{transform:'none'}, {transform:shifted}] : [{transform:shifted}, {transform:'none'}],
      {duration:360, easing:'cubic-bezier(.35,0,.2,1)', fill:'both'}
    );
    try { await animation.finished; } catch { return; }
    if (!mounted) return;
    departing = null;
    animation.cancel();
    animation = null;
    await tick();
    const next = queued;
    queued = null;
    if (next && !sameDay(next, selectedDate)) void navigate(next);
  }
  function slideCalendar(node: HTMLElement, side: number) {
    if (!motion || matchMedia('(prefers-reduced-motion: reduce)').matches) return {duration:0};
    const horizontal = motion === 'left' || motion === 'right';
    const sign = motion === 'left' || motion === 'up' ? 1 : -1;
    return fly(node, {
      x: horizontal ? (side * sign * 100) + '%' : 0,
      y: horizontal ? 0 : side * sign * 48,
      duration: slideDuration, easing: cubicInOut
    });
  }

  async function changeView(date: Date, view: 'week' | 'months') {
    const changingYear = view === 'months' && calendarView === 'months';
    if (changingYear && date.getFullYear() === selectedDate.getFullYear()) {
      onSelect(date);
      return;
    }
    motion = changingYear ? (date > selectedDate ? 'left' : 'right') : (view === 'months' ? 'up' : 'down');
    const fromHeight = calendarWindow.getBoundingClientRect().height;
    const monthsScroll = changingYear ? calendarWindow.querySelector('.calendar-page:not([inert]) .months')?.scrollTop : 0;
    heightAnimation?.cancel();
    queued = null;
    departing = null;
    animation?.cancel();
    animation = null;
    onSelect(date, view);
    await tick();
    if (!mounted) return;
    const page = calendarWindow.querySelector<HTMLElement>('.calendar-page:not([inert])');
    if (!page) return;
    if (monthsScroll) page.querySelector('.months')?.scrollTo({top:monthsScroll, behavior:'instant'});
    const toHeight = page.offsetHeight;
    if (Math.abs(toHeight - fromHeight) > 1 && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
      heightAnimation = calendarWindow.animate(
        [{height:fromHeight + 'px'}, {height:toHeight + 'px'}],
        {duration:slideDuration, easing:'cubic-bezier(.65,0,.35,1)'}
      );
    }
  }

  function step(direction: number) {
    if (calendarView === 'months') {
      const year = selectedDate.getFullYear() + direction;
      const month = selectedDate.getMonth();
      const lastDay = new Date(year, month + 1, 0).getDate();
      void changeView(new Date(year, month, Math.min(selectedDate.getDate(), lastDay)), 'months');
    } else {
      void navigate(offset(queued ?? selectedDate, direction * 7));
    }
  }

  async function openWeek(date: Date) {
    await changeView(date, 'week');
    band?.querySelector<HTMLButtonElement>('[data-date="' + toDateInputValue(date) + '"] .day-head')?.focus({preventScroll:true});
  }
  type WeekTouch = {
    id: number; x: number; y: number;
  };
  let touch: WeekTouch | null = null;

  function scrollWeekWithWheel(event: WheelEvent & { currentTarget: HTMLElement }) {
    const mode = event.deltaMode;
    if (!event.cancelable || event.defaultPrevented || event.ctrlKey || event.metaKey ||
        event.shiftKey || event.altKey || event.deltaX !== 0 || !event.deltaY) return;

    const days = event.currentTarget;
    const forward = event.deltaY > 0;
    const maxLeft = days.scrollWidth - days.clientWidth;
    if (forward ? days.scrollLeft >= maxLeft - 1 : days.scrollLeft <= 0) return;

    // Let long appointment lists scroll normally until they reach their edge.
    const list = event.target instanceof Element ? event.target.closest<HTMLElement>('.entries') : null;
    if (list && (forward ? list.scrollTop + list.clientHeight < list.scrollHeight - 1 : list.scrollTop > 0)) return;

    let distance = event.deltaY;
    if (mode === WheelEvent.DOM_DELTA_LINE) distance *= parseFloat(getComputedStyle(days).lineHeight) || 16;
    if (mode === WheelEvent.DOM_DELTA_PAGE) distance *= days.clientWidth;
    event.preventDefault();
    // Restore snapping after the wheel motion settles.
    days.style.scrollSnapType = 'none';
    days.scrollLeft += distance;
  }

  function startSwipe(event: TouchEvent) {
    touch = null;
    if (event.touches.length !== 1 || !(event.target instanceof Element) ||
        event.target.closest('nav, .weather')) return;
    const finger = event.touches[0];
    if (compact && event.target.closest('.days')) return;
    touch = {id:finger.identifier, x:finger.clientX, y:finger.clientY};
  }

  function trackSwipe(event: TouchEvent) {
    if (!touch) return;
    const finger = event.touches[0];
    if (event.touches.length !== 1 || finger.identifier !== touch.id) {
      touch = null;
      return;
    }
    const dy = Math.abs(finger.clientY - touch.y);
    const dx = Math.abs(finger.clientX - touch.x);
    if (dy > 12 && dy > dx) touch = null;
  }

  function finishSwipe(event: TouchEvent) {
    const start = touch;
    touch = null;
    const finger = event.changedTouches[0];
    if (!start || event.touches.length || finger.identifier !== start.id) return;
    const dx = finger.clientX - start.x;
    const distance = Math.abs(dx);
    if (distance < 52 || distance < 1.5 * Math.abs(finger.clientY - start.y)) return;

    if (event.cancelable) event.preventDefault();
    step(dx < 0 ? 1 : -1);
  }
  function time(e:EventDto,day:Date) { return e.allDay?'Ganztägig':Date.parse(e.startAt)<+day?'Fortlaufend':clock.format(new Date(e.startAt)); }
  function edit(e:EventDto) {sheet=null;onEdit(e);}
  function create() {sheet=null;onCreate();}
</script>
<main use:weekWheelSwipe={calendarView === 'week' ? step : undefined} class="minimal-week" class:dark-ink={tone === 'dark'} bind:clientWidth={width} bind:clientHeight={height}
  style:--week-backdrop-opacity={photo?.textBackdropOpacity}
  on:touchstart|passive={startSwipe} on:touchmove|passive={trackSwipe}
  on:touchend|nonpassive={finishSwipe} on:touchcancel={() => touch = null}>
  <header bind:this={header} bind:clientHeight={headerHeight}
    style:--clock-shade={headerShades?.clock} style:--weather-shade={headerShades?.weather}>
    <div><div class="clock">{clock.format(now)}</div><div class="date">{dateLabel.format(now)}</div></div>
    <button class="weather" aria-label="Wetter" on:click={()=>sheet='weather'}><slot name="weather"/></button>
  </header>
  <section aria-label={calendarView === 'months' ? 'Monatsübersicht' : 'Wochenkalender'}>
    <div class="toolbar">
      <nav aria-label="Kalendernavigation">
        <button aria-label="Monatsübersicht" aria-pressed={calendarView === 'months'}
          title={calendarView === 'months' ? 'Wochenansicht anzeigen' : 'Monatsübersicht anzeigen'}
          on:click={()=>changeView(selectedDate, calendarView === 'months' ? 'week' : 'months')}>
          {#if calendarView === 'months'}<Columns3 size={18}/>{:else}<CalendarDays size={18}/>{/if}
        </button>
        <button aria-label={calendarView === 'months' ? 'Vorheriges Jahr' : 'Vorherige Woche'} on:click={()=>step(-1)}><ChevronLeft size={18}/></button>
        <button class="week-label" title={calendarView === 'months' ? 'Zum aktuellen Jahr' : 'Zur aktuellen Woche'}
          on:click={()=>calendarView === 'months' ? changeView(startOfDay(now), 'months') : navigate(startOfDay(now))}>
          {calendarView === 'months' ? selectedDate.getFullYear() : weekLabel}
        </button>
        <button aria-label={calendarView === 'months' ? 'Nächstes Jahr' : 'Nächste Woche'} on:click={()=>step(1)}><ChevronRight size={18}/></button>
      </nav>
      <nav aria-label="Dashboard-Werkzeuge">
        <button aria-label="Wochenplaner" title="Wochenplaner" on:click={onPlanner}><CalendarClock size={18}/></button>
        {#if todoEnabled}<button aria-label="Aufgaben" title="Aufgaben" on:click={()=>sheet='tasks'}><ListTodo size={18}/></button>{/if}
        {#if isDesktop()}
          {#if musicEnabled}<MusoLauncher/>{/if}
        {:else}
          <a aria-label="Muso herunterladen" title="Muso herunterladen" href="https://github.com/Hubertoink/Muso/releases/latest" target="_blank" rel="noopener noreferrer"><Music2 size={18}/></a>
        {/if}
        {#if hueEnabled}<button aria-label="Licht" title="Philips Hue" on:click={onHue}><Lightbulb size={18}/></button>{/if}
        <a aria-label="Einstellungen" title="Einstellungen" href="/settings"><Settings size={18}/></a>
        <button class="add" aria-label="Neuer Termin" title="Neuer Termin" on:click={create}><Plus size={20}/><span>Neuer Termin</span></button>
      </nav>
    </div>
    <div class="calendar-window" bind:this={calendarWindow}>
      {#key calendarView === 'months' ? selectedDate.getFullYear() : 'week'}
        <div class="calendar-page" in:slideCalendar={1} out:slideCalendar={-1}>
          {#if calendarView === 'months'}
            <MinimalMonths year={selectedDate.getFullYear()} {now} {events} {dotBg} onSelect={openWeek}/>
          {:else}
            <div class="week-window">
              <div class="week-band" bind:this={band}>
                {#each pages as page (compact ? 'mobile' : page[0].date.getTime())}
                  <div class="days hover-scroll" use:revealDay={selectedDate} inert={page === departing}
                    on:wheel|nonpassive={scrollWeekWithWheel}>
                    {#each page as day (day.date.getTime())}
                      <article data-date={toDateInputValue(day.date)} class:today={sameDay(day.date,now)} class:past={day.date<startOfDay(now)}>
                        <button class="day-head" aria-label={dateLabel.format(day.date)} on:click={()=>{onSelect(day.date);sheet='day';}}>
                          <span>{formatGermanDayLabel(day.date)}</span><b>{day.date.getDate()}</b>
                        </button>
                        <div class="entries hover-scroll">
                          {#each day.holidays as h}<div class="holiday">{h.title}</div>{/each}
                          {#each day.entries as e}
                            {@const color=eventColor(e)}
                            <button class="event" on:click={()=>edit(e)}>
                              <small><i class={dotBg[color as TagColorKey] ?? 'unassigned'} style:background-color={color?.startsWith('#')?color:undefined}></i>{time(e,day.date)}</small>
                              <WeekEventDetails event={e}/>
                            </button>
                          {/each}
                          {#each day.tasks as task}
                            <button class="event" on:click={()=>editingTask=task}><small><ListTodo size={12}/>Aufgabe</small><span>{task.title}</span></button>
                          {/each}
                        </div>
                      </article>
                    {/each}
                  </div>
                {/each}
              </div>
            </div>
          {/if}
        </div>
      {/key}
    </div>
  </section>
</main>
{#if sheet}
  <SideSheet title={sheet==='day'?dateLabel.format(selectedDate):sheet==='tasks'?'Aufgaben':'Wetter'} onClose={()=>sheet=null}>
    {#if sheet==='day'}
      {#each selected.holidays as holiday}<p>{holiday.title}</p>{/each}
      {#each selected.entries as e}
        <button class="day-entry" on:click={()=>edit(e)}><WeekEventDetails event={e}/><small>{time(e,selected.date)}</small></button>
      {/each}
      {#each selected.tasks as task}<button class="day-entry" on:click={()=>editingTask=task}>{task.title}<small>Aufgabe</small></button>{/each}
      {#if !selected.entries.length && !selected.holidays.length && !selected.tasks.length}<p>Keine Termine oder Aufgaben.</p>{/if}
      <button class="new-event" on:click={create}><Plus size={16}/>Termin erstellen</button>
    {:else if sheet==='tasks'}<slot name="tasks"/>
    {:else}<slot name="forecast"/>{/if}
  </SideSheet>
{/if}
{#if editingTask}
  <TodoModal open minimal mode="edit" item={editingTask} onClose={()=>editingTask=null} onSaved={()=>window.dispatchEvent(new Event('todos-changed'))}/>
{/if}

<style>
  :global(html:has(.minimal-week)) {overscroll-behavior-x:none;}
  .minimal-week {
    --week-ink: #fff;
    --week-muted: #e6eaed;
    --week-person: color-mix(in srgb, var(--dashbo-accent-light, #b3daca) 15%, var(--week-ink));
    --scrim-rgb: 8 13 18;
    --scrim-opacity: var(--week-backdrop-opacity, 70%);
    --week-edge: 4vw;
    --week-top: 4vh;
    --week-bottom: 4vh;
    -webkit-tap-highlight-color:rgb(128 128 128 / 12%);
    display:flex;flex-direction:column;justify-content:space-between;height:100%;min-height:0;
    color:var(--week-ink);font-variant-numeric:tabular-nums;padding:var(--week-top) var(--week-edge) var(--week-bottom);
  }
  .dark-ink {
    --week-ink: #121b20;
    --week-muted: #293439;
    --scrim-rgb: 249 247 240;
    --scrim-opacity: var(--week-backdrop-opacity, 72%);
  }
  /* The solid part follows the actual text area, including a wrapped mobile toolbar. */
  header,section {position:relative;isolation:isolate;}
  header::before,section::before {
    content:"";position:absolute;z-index:-1;pointer-events:none;
    inset-inline:calc(-1 * var(--week-edge));
  }
  header::before {
    top:calc(-1 * var(--week-top));bottom:-7vh;
    background:linear-gradient(to right,rgb(var(--scrim-rgb) / var(--clock-shade,var(--scrim-opacity))) 42%,
      rgb(var(--scrim-rgb) / var(--weather-shade,var(--scrim-opacity))) 70%);
    mask-image:linear-gradient(to top,transparent,#000 7vh);
  }
  section::before {top:-8vh;bottom:calc(-1 * var(--week-bottom));background:linear-gradient(to bottom,transparent,rgb(var(--scrim-rgb) / var(--scrim-opacity)) 8vh);}
  header,.toolbar,nav,.day-head,.day-entry,.new-event {display:flex;align-items:center;}
  header,.toolbar,.day-entry {justify-content:space-between;}
  header {align-items:flex-start;}
  .clock {font-size:clamp(64px,8vw,128px);font-weight:200;line-height:.9;letter-spacing:-.04em;}
  .date {margin-top:10px;font-size:17px;font-weight:300;color:var(--week-muted);}
  .weather {text-align:right;}
  .toolbar {gap:8px;flex-wrap:wrap;margin-bottom:18px;}
  nav {gap:4px;position:relative;}
  nav[aria-label="Dashboard-Werkzeuge"] {max-width:100%;flex-wrap:wrap;}
  nav button,nav a {min-width:40px;height:40px;padding:0 8px;display:grid;place-items:center;border-radius:50px;color:var(--week-muted);}
  nav :is(button,a):hover,nav .add {background:color-mix(in srgb,currentColor 10%,transparent);color:var(--week-ink);}
  .add span {display:none;}
  .week-label,.day-head span {font-size:13px;font-weight:500;letter-spacing:.08em;text-transform:uppercase;}
  .calendar-window {position:relative;overflow:clip;}
  .calendar-page:global([inert]) {position:absolute;inset:0 0 auto;pointer-events:none;}
  .week-window {overflow:hidden;--week-gap:2vw;}
  .week-band {display:grid;grid-auto-flow:column;grid-auto-columns:100%;column-gap:var(--week-gap);}
  .days {min-width:0;display:grid;grid-template-columns:repeat(7,minmax(0,1fr));gap:var(--week-gap);height:34vh;position:relative;}
  article {min-width:0;min-height:0;display:flex;flex-direction:column;border-top:1px solid color-mix(in srgb,currentColor 30%,transparent);padding-top:13px;}
  article.today {border-top-color:currentColor;}
  article.past {color:var(--week-muted);border-top-style:dashed;}
  .day-head {gap:8px;align-items:baseline;text-align:left;margin-bottom:12px;}
  .day-head span,small {color:var(--week-muted,#bbb);}
  .day-head b {font-weight:300;font-size:26px;}
  .entries {display:grid;align-content:start;gap:12px;overflow:auto;}
  .days {scrollbar-gutter:auto;}
  @media (any-hover:hover) {
    .hover-scroll:hover {--scroll-thumb:color-mix(in srgb,var(--week-ink) 40%,transparent);}
  }
  .event {display:grid;text-align:left;gap:2px;font-size:16px;line-height:1.25;overflow-wrap:anywhere;}
  .minimal-week :is(button,a):focus-visible {outline:2px solid currentColor;outline-offset:-2px;border-radius:3px;}
  @media (hover:hover) {.event:hover {background:color-mix(in srgb,currentColor 6%,transparent);}}
  small {font-size:12px;display:flex;align-items:center;gap:6px;}
  i {width:5px;height:5px;flex:none;border-radius:50%;}
  i.unassigned {background-color:#ccc;}
  .holiday {color:var(--week-muted);font-size:14px;text-align:right;}
  .day-entry {width:100%;padding:12px 0;border-bottom:1px solid #ffffff24;text-align:left;gap:12px;}
  .new-event {gap:8px;margin:20px 0 0 auto;}
  @media(max-width:900px){
    .minimal-week {--week-bottom:env(safe-area-inset-bottom,0px);}
    .week-window {--week-gap:6vw;}
    .days {--day-gap:clamp(12px,3vw,24px);grid-template-columns:none;grid-auto-flow:column;
      grid-auto-columns:calc((100% - 3 * var(--day-gap)) / 4);height:44vh;
      overflow-x:auto;overscroll-behavior-x:contain;scroll-snap-type:x mandatory;gap:var(--day-gap);}
    article {scroll-snap-align:start;}
  }
  @media(max-width:700px){.days {grid-auto-columns:calc((100% - 2 * var(--day-gap)) / 3);}}
  @media(max-width:480px){.days {grid-auto-columns:calc((100% - var(--day-gap)) / 2);}}
  @media(max-width:600px){
    .minimal-week {--week-edge:16px;--week-top:max(20px,env(safe-area-inset-top));gap:24px;overflow-y:auto;}
    .toolbar {display:grid;gap:8px;margin-bottom:12px;}
    nav {gap:0;}
    nav button,nav a,.day-head {min-height:44px;min-width:44px;}
    nav .add {display:flex;align-items:center;gap:5px;margin-left:auto;padding-inline:12px;}
    .add span {display:inline;font-size:14px;}
    .days {height:clamp(170px,42dvh,420px);}
  }
  @media(max-height:520px){.minimal-week {overflow-y:auto;gap:30px;}.days {min-height:150px;}}
</style>
