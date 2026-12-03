<script lang="ts">
  import { onMount, setContext, tick } from 'svelte';
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import CalendarClock from '@lucide/svelte/icons/calendar-clock';
  import Lightbulb from '@lucide/svelte/icons/lightbulb';
  import ListTodo from '@lucide/svelte/icons/list-todo';
  import Music2 from '@lucide/svelte/icons/music-2';
  import Plus from '@lucide/svelte/icons/plus';
  import Settings from '@lucide/svelte/icons/settings';
  import { fetchTodos, type EventDto, type HolidayDto, type TagColorKey, type TodoItemDto } from '$lib/api';
  import { plannerTaskDate } from '$lib/taskSources';
  import TodoModal from './TodoModal.svelte';
  import { formatGermanDayLabel, sameDay, startOfDay } from '$lib/date';
  import { toDateInputValue } from '$lib/planner/quickAdd';
  import SideSheet from './SideSheet.svelte';
  import MusoLauncher from './MusoLauncher.svelte';
  import { isDesktop } from '$lib/desktop';

  export let now: Date;
  export let selectedDate: Date;
  export let events: EventDto[];
  export let holidays: HolidayDto[];
  export let dotBg: Record<TagColorKey,string>;
  export let todoEnabled: boolean;
  export let musicEnabled: boolean;
  export let hueEnabled: boolean;
  export let onSelect: (date:Date) => void;
  export let onCreate: () => void;
  export let onEdit: (event:EventDto) => void;
  export let onHue: () => void;
  export let onPlanner: () => void;
  export let onToday: () => void;
  setContext('minimalSheet', true);

  let sheet: 'day'|'tasks'|'weather'|null = null;
  let strip: HTMLElement;
  let tasks: TodoItemDto[] = [];
  let editingTask: TodoItemDto | null = null;
  let mounted = false;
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
    const refresh=()=>void loadTasks(todoEnabled);
    window.addEventListener('todos-changed',refresh);
    const timer=setInterval(refresh,60_000);
    return ()=>{++taskRequest;clearInterval(timer);window.removeEventListener('todos-changed',refresh);};
  });
  const dateLabel = new Intl.DateTimeFormat('de-DE',{weekday:'long',day:'numeric',month:'long'});
  const clock = new Intl.DateTimeFormat('de-DE',{hour:'2-digit',minute:'2-digit'});
  function offset(date:Date, days:number) { return new Date(date.getFullYear(),date.getMonth(),date.getDate()+days); }
  $: monday = offset(selectedDate,-((selectedDate.getDay()+6)%7));
  $: week = Array.from({length:7},(_,i) => {
    const date=offset(monday,i), end=offset(date,1).getTime();
    const entries=events.filter(e => Date.parse(e.startAt)<end && (Date.parse(e.startAt)>=+date || (e.endAt && Date.parse(e.endAt)>+date)))
      .sort((a,b)=>Number(b.allDay)-Number(a.allDay) || Date.parse(a.startAt)-Date.parse(b.startAt));
    const dayTasks=tasks.filter(item=>{
      const scheduled=plannerTaskDate(item);
      return scheduled && sameDay(new Date(scheduled),date);
    });
    return {date,entries,tasks:dayTasks,holidays:holidays.filter(h=>h.date===toDateInputValue(date))};
  });
  $: selected = week.find(day=>sameDay(day.date,selectedDate))!;
  $: weekDistance=Math.round((+monday - +offset(now,-((now.getDay()+6)%7)))/604800000);
  $: weekLabel=weekDistance===0?'Diese Woche':weekDistance===1?'Nächste Woche':weekDistance===-1?'Letzte Woche':
    monday.toLocaleDateString('de-DE',{day:'numeric',month:'short'})+' – '+week[6].date.toLocaleDateString('de-DE',{day:'numeric',month:'short'});
  async function revealDay(node:HTMLElement,date:Date) {
    await tick();
    const day=node.children[(date.getDay()+6)%7] as HTMLElement;
    if(day && node.scrollWidth>node.clientWidth) node.scrollLeft=day.offsetLeft;
  }
  $: if(strip) void revealDay(strip,selectedDate);
  function time(e:EventDto,day:Date) { return e.allDay?'Ganztägig':Date.parse(e.startAt)<+day?'Fortlaufend':clock.format(new Date(e.startAt)); }
  function edit(e:EventDto) {sheet=null;onEdit(e);}
  function create() {sheet=null;onCreate();}
</script>
<main class="minimal-week">
  <header>
    <div><div class="clock">{clock.format(now)}</div><div class="date">{dateLabel.format(now)}</div></div>
    <button class="weather" aria-label="Wetter" on:click={()=>sheet='weather'}><slot name="weather"/></button>
  </header>
  <section aria-label="Wochenkalender">
    <div class="toolbar">
      <nav aria-label="Wochennavigation">
        <button aria-label="Vorherige Woche" on:click={()=>onSelect(offset(selectedDate,-7))}><ChevronLeft size={18}/></button>
        <button class="week-label" title="Zur aktuellen Woche" on:click={onToday}>{weekLabel}</button>
        <button aria-label="Nächste Woche" on:click={()=>onSelect(offset(selectedDate,7))}><ChevronRight size={18}/></button>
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
        <button class="add" aria-label="Neuer Termin" title="Neuer Termin" on:click={create}><Plus size={20}/></button>
      </nav>
    </div>
    <div class="days" bind:this={strip}>
      {#each week as day (day.date.getTime())}
        <article class:today={sameDay(day.date,now)} class:past={day.date<startOfDay(now)}>
          <button class="day-head" aria-label={dateLabel.format(day.date)} on:click={()=>{onSelect(day.date);sheet='day';}}>
            <span>{formatGermanDayLabel(day.date)}</span><b>{day.date.getDate()}</b>
          </button>
          <div class="entries">
            {#each day.holidays as h}<div class="holiday">{h.title}</div>{/each}
            {#each day.entries as e}
              {@const color=e.tag?.color ?? e.persons?.[0]?.color ?? e.person?.color}
              <button class="event" on:click={()=>edit(e)}>
                <small><i class={dotBg[color as TagColorKey] ?? ''} style:background-color={color?.startsWith('#')?color:undefined}></i>{time(e,day.date)}</small>
                <span>{e.title}</span>
              </button>
            {/each}
            {#each day.tasks as task}
              <button class="event" on:click={()=>editingTask=task}><small><ListTodo size={12}/>Aufgabe</small><span>{task.title}</span></button>
            {/each}
          </div>
        </article>
      {/each}
    </div>
  </section>
</main>
{#if sheet}
  <SideSheet title={sheet==='day'?dateLabel.format(selectedDate):sheet==='tasks'?'Aufgaben':'Wetter'} onClose={()=>sheet=null}>
    {#if sheet==='day'}
      {#each selected.holidays as holiday}<p>{holiday.title}</p>{/each}
      {#each selected.entries as e}<button class="day-entry" on:click={()=>edit(e)}>{e.title}<small>{time(e,selected.date)}</small></button>{/each}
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
  .minimal-week {--dim:#ffffffad;display:flex;flex-direction:column;justify-content:space-between;height:100%;min-height:0;color:white;font-family:Inter,"Segoe UI",sans-serif;font-variant-numeric:tabular-nums;background:linear-gradient(to bottom,#0005,transparent 25%),linear-gradient(to top,#000b,transparent 55%);padding:4vh 4vw;}
  header,.toolbar,nav,.day-head,.day-entry,.new-event {display:flex;align-items:center;}
  header,.toolbar,.day-entry {justify-content:space-between;}
  header {align-items:flex-start;}
  .clock {font-size:clamp(64px,8vw,128px);font-weight:200;line-height:.9;letter-spacing:-.04em;}
  .date {margin-top:10px;font-size:17px;font-weight:300;color:var(--dim);}
  .weather {text-align:right;}
  .toolbar {gap:8px;flex-wrap:wrap;margin-bottom:18px;}
  nav {gap:4px;position:relative;}
  nav[aria-label="Dashboard-Werkzeuge"] {max-width:100%;flex-wrap:wrap;}
  nav button,nav a {min-width:40px;height:40px;padding:0 8px;display:grid;place-items:center;border-radius:50px;color:var(--dim);}
  nav :is(button,a):hover,.add {background:#ffffff18;color:white;}
  nav .add {background:#ffffff20;}
  .week-label,.day-head span {font-size:13px;font-weight:500;letter-spacing:.08em;text-transform:uppercase;}
  .days {display:grid;grid-template-columns:repeat(7,minmax(0,1fr));gap:2vw;height:34vh;position:relative;}
  article {min-width:0;min-height:0;display:flex;flex-direction:column;border-top:1px solid #ffffff38;padding-top:13px;}
  article.today {border-top:2px solid white;padding-top:12px;}
  article.past {opacity:.55;}
  .day-head {gap:8px;align-items:baseline;text-align:left;margin-bottom:12px;}
  .day-head span,small {color:var(--dim,#bbb);}
  .day-head b {font-weight:300;font-size:26px;}
  .entries {display:grid;align-content:start;gap:12px;overflow:auto;scrollbar-width:thin;}
  .event {display:grid;text-align:left;gap:2px;font-size:16px;line-height:1.25;overflow-wrap:anywhere;}
  .event:hover span {text-decoration:underline;text-underline-offset:3px;}
  small {font-size:12px;display:flex;align-items:center;gap:6px;}
  i {width:5px;height:5px;flex:none;border-radius:50%;}
  i:empty:not([class]),i[class=""] {background-color:#ccc;}
  .holiday {color:var(--dim);font-size:14px;}
  .day-entry {width:100%;padding:12px 0;border-bottom:1px solid #ffffff24;text-align:left;gap:12px;}
  .new-event {gap:8px;margin:20px 0 0 auto;}
  @media(max-width:900px){.days {grid-template-columns:repeat(7,minmax(144px,42vw));height:40vh;overflow-x:auto;scroll-snap-type:x proximity;gap:6vw;}article {scroll-snap-align:start;}}
  @media(max-width:520px){.toolbar {align-items:flex-start;}.toolbar nav:last-child {margin-left:auto;}nav {gap:0;}}
  @media(max-height:520px){.minimal-week {overflow-y:auto;gap:30px;}.days {min-height:150px;}}
</style>
