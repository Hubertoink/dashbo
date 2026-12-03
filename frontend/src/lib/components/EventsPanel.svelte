<script lang="ts">
  import type { EventDto, HolidayDto, TagColorKey } from '$lib/api';
  import { fetchEvents, fetchTodos, type TodoItemDto } from '$lib/api';
  import type { DashboardSuggestionDto } from '$lib/components/CalendarMonth.svelte';
  import Search from '@lucide/svelte/icons/search';
  import Plus from '@lucide/svelte/icons/plus';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import X from '@lucide/svelte/icons/x';
  import Repeat2 from '@lucide/svelte/icons/repeat-2';
  import MapPin from '@lucide/svelte/icons/map-pin';
  import EllipsisVertical from '@lucide/svelte/icons/ellipsis-vertical';
  import { onDestroy, onMount } from 'svelte';
  import { formatGermanShortDate, sameDay, startOfDay, endOfDay } from '$lib/date';

  import SideSheet from './SideSheet.svelte';
  import TodoModal from './TodoModal.svelte';
  import SheetIcon from './SheetIcon.svelte';

  export let selectedDate: Date;
  export let now: Date;
  export let allowVoice = false;
  export let voiceAnchor: HTMLElement | null = null;
  export let voiceActive = false;
  export let monthAnchor: Date | null = null;
  export let events: EventDto[];
  export let holidays: HolidayDto[] = [];
  export let suggestions: DashboardSuggestionDto[] = [];
  export let onCreate: () => void;
  export let onCreateFromSuggestion: ((s: DashboardSuggestionDto) => void) | null = null;
  export let onDismissSuggestion: ((s: DashboardSuggestionDto) => void) | null = null;
  export let onEdit: (e: EventDto) => void;
  export let onSelectDate: ((d: Date) => void) | null = null;
  export let tone: 'light' | 'dark' = 'light';

  let panelActivated = false;
  let actionToggle: HTMLButtonElement;
  let actionGroup: HTMLDivElement;
  let actionsFocused = false;
  let hideTimer: ReturnType<typeof setTimeout> | null = null;
  $: actionsExpanded = panelActivated || (allowVoice && voiceActive);

  let selectedTodo: TodoItemDto | null = null;
  let searchOpen = false;
  let searchQuery = '';
  let searchError: string | null = null;
  let searchInputEl: HTMLInputElement | null = null;
  type SearchScope = 'global' | 'month';
  let searchScope: SearchScope = 'global';
  let todosSearchBusy = false;
  let eventSearchBusy = false;
  let eventSearchRequestId = 0;
  let globalSearchEvents: EventDto[] = [];
  let globalSearchEventsLoadedAt = 0;
  let monthSearchEvents: EventDto[] = [];
  let monthSearchEventsLoadedAt = 0;
  let monthSearchEventsKey = '';

  let todosIndex: TodoItemDto[] = [];
  let todosLoadedAt = 0;
  let todosRequestId = 0;
  const TODOS_INDEX_TTL_MS = 60_000;
  const SEARCH_EVENTS_TTL_MS = 5 * 60_000;
  const GLOBAL_SEARCH_PAST_YEARS = 5;
  const GLOBAL_SEARCH_FUTURE_YEARS = 5;
  const SEARCH_MAX_RESULTS = 60;

  $: searchBusy = todosSearchBusy || eventSearchBusy;

  $: isToday = sameDay(selectedDate, now);
  $: header = selectedDate.toLocaleDateString('de-DE',{weekday:'long', day:'numeric', month:'long'});

  function open() {
    onCreate();
  }

  export function activatePanel() {
    panelActivated = true;
  }

  function closeActions() {
    if (voiceActive) return;
    if (actionGroup?.contains(document.activeElement)) actionToggle.focus({preventScroll:true});
    panelActivated = false;
  }

  function toggleActions() {
    if (actionsExpanded) closeActions();
    else activatePanel();
  }

  function agendaClick(event: MouseEvent) {
    if (event.target instanceof Element && !event.target.closest('button, a, input, [data-today-actions]')) toggleActions();
  }

  function agendaEscape(event: KeyboardEvent) {
    if (event.key !== 'Escape' || !actionsExpanded || voiceActive || document.querySelector('dialog:modal')) return;
    event.stopPropagation();
    closeActions();
    actionToggle.focus({preventScroll:true});
  }

  function scheduleClose(open: boolean, busy: boolean) {
    if (hideTimer) clearTimeout(hideTimer);
    hideTimer = null;
    if (open && !busy) hideTimer = setTimeout(() => {
      hideTimer = null;
      if (document.querySelector('dialog:modal')) scheduleClose(true, false);
      else closeActions();
    }, 10_000);
  }
  $: scheduleClose(panelActivated, voiceActive || actionsFocused || searchOpen);

  async function ensureTodosLoaded(force = false) {
    const fresh = !force && todosLoadedAt > 0 && Date.now() - todosLoadedAt < TODOS_INDEX_TTL_MS;
    if (fresh || (!force && todosSearchBusy)) return;

    const requestId = ++todosRequestId;
    todosSearchBusy = true;
    searchError = null;
    try {
      const data = await fetchTodos();
      if (requestId !== todosRequestId) return;
      todosIndex = Array.isArray(data?.items) ? data.items : [];
      todosLoadedAt = Date.now();
    } catch (e: any) {
      if (requestId === todosRequestId) searchError = e?.message ? String(e.message) : 'Todos konnten nicht geladen werden.';
    } finally {
      if (requestId === todosRequestId) todosSearchBusy = false;
    }
  }

  onMount(() => {
    const invalidateTodos = () => {
      todosRequestId++;
      todosLoadedAt = 0;
      todosSearchBusy = false;
      todosIndex = [];
      if (searchOpen) void ensureTodosLoaded(true);
    };
    window.addEventListener('todos-changed', invalidateTodos);
    return () => window.removeEventListener('todos-changed', invalidateTodos);
  });

  function globalSearchRange() {
    const now = new Date();
    const start = new Date(now.getFullYear() - GLOBAL_SEARCH_PAST_YEARS, 0, 1);
    start.setHours(0, 0, 0, 0);
    const end = new Date(now.getFullYear() + GLOBAL_SEARCH_FUTURE_YEARS, 11, 31);
    end.setHours(23, 59, 59, 999);
    return { start, end };
  }

  function monthSearchRange() {
    const anchor = monthAnchor ?? selectedDate;
    const start = new Date(anchor.getFullYear(), anchor.getMonth(), 1);
    start.setHours(0, 0, 0, 0);
    const end = new Date(anchor.getFullYear(), anchor.getMonth() + 1, 0);
    end.setHours(23, 59, 59, 999);
    return { start, end, key: `${anchor.getFullYear()}-${String(anchor.getMonth() + 1).padStart(2, '0')}` };
  }

  async function ensureSearchEventsLoaded(scope: SearchScope = searchScope, force = false) {
    const requestId = ++eventSearchRequestId;
    const now = Date.now();
    eventSearchBusy = true;
    searchError = null;

    try {
      if (scope === 'month') {
        const { start, end, key } = monthSearchRange();
        const fresh = !force && monthSearchEventsKey === key && monthSearchEventsLoadedAt > 0 && now - monthSearchEventsLoadedAt < SEARCH_EVENTS_TTL_MS;
        if (fresh) return;
        const data = await fetchEvents(start, end);
        if (requestId !== eventSearchRequestId) return;
        monthSearchEvents = Array.isArray(data) ? data : [];
        monthSearchEventsKey = key;
        monthSearchEventsLoadedAt = Date.now();
        return;
      }

      const fresh = !force && globalSearchEventsLoadedAt > 0 && now - globalSearchEventsLoadedAt < SEARCH_EVENTS_TTL_MS;
      if (fresh) return;
      const { start, end } = globalSearchRange();
      const data = await fetchEvents(start, end);
      if (requestId !== eventSearchRequestId) return;
      globalSearchEvents = Array.isArray(data) ? data : [];
      globalSearchEventsLoadedAt = Date.now();
    } catch (e: any) {
      if (requestId === eventSearchRequestId) {
        searchError = e?.message ? String(e.message) : 'Kalender konnte nicht geladen werden.';
      }
    } finally {
      if (requestId === eventSearchRequestId) eventSearchBusy = false;
    }
  }

  function eventSearchKey(event: EventDto) {
    return event.occurrenceId ?? `${event.id}:${event.startAt}`;
  }

  function mergeEventIndexes(primary: EventDto[], fallback: EventDto[]) {
    const byKey = new Map<string, EventDto>();
    for (const event of primary ?? []) byKey.set(eventSearchKey(event), event);
    for (const event of fallback ?? []) byKey.set(eventSearchKey(event), event);
    return Array.from(byKey.values());
  }

  function overlapsRange(startIso: string | null | undefined, endIso: string | null | undefined, start: Date, end: Date) {
    if (!startIso) return false;
    const itemStart = new Date(startIso);
    if (Number.isNaN(itemStart.getTime())) return false;
    const itemEnd = endIso ? new Date(endIso) : itemStart;
    if (Number.isNaN(itemEnd.getTime())) return false;
    return itemStart <= end && itemEnd >= start;
  }

  function setSearchScope(next: SearchScope) {
    if (searchScope === next) return;
    searchScope = next;
    void ensureSearchEventsLoaded(next);
    setTimeout(() => searchInputEl?.focus(), 0);
  }

  function openSearch() {
    panelActivated = true;
    searchOpen = true;
    void ensureTodosLoaded();
    void ensureSearchEventsLoaded(searchScope);
    setTimeout(() => searchInputEl?.focus(), 0);
  }

  $: if (searchOpen && searchScope === 'month' && monthSearchEventsKey && monthSearchEventsKey !== monthSearchRange().key) {
    void ensureSearchEventsLoaded('month');
  }

  function closeSearch() {
    searchOpen = false;
    searchError = null;
  }

  function normalizeForSearch(value: unknown): string {
    return String(value ?? '')
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .toLowerCase()
      .trim();
  }

  function tokenizeSearch(value: string): string[] {
    return normalizeForSearch(value)
      .split(/\s+/)
      .map((t) => t.trim())
      .filter(Boolean);
  }

  function formatDateTimeLabel(iso: string | null | undefined) {
    if (!iso) return '';
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return '';
    return d.toLocaleString('de-DE', {
      day: '2-digit',
      month: '2-digit',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit'
    });
  }

  function formatDateLabel(iso: string | null | undefined) {
    if (!iso) return '';
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return '';
    return d.toLocaleDateString('de-DE', {
      day: '2-digit',
      month: '2-digit',
      year: 'numeric'
    });
  }

  function formatTodoMeta(todo: TodoItemDto) {
    const due = formatDateTimeLabel(todo.dueAt ?? null);
    const state = todo.completed ? 'Erledigt' : 'Offen';
    const list = todo.listId?.startsWith('dashbo:') ? 'Dashbo' : todo.connectionLabel || 'Todo';
    if (due) return `${list} · ${state} · Fällig ${due}`;
    return `${list} · ${state}`;
  }

  function formatEventMeta(event: EventDto) {
    const when = event.allDay
      ? `${formatDateLabel(event.startAt)} · Ganztägig`
      : formatDateTimeLabel(event.startAt);
    const where = event.location ? ` · ${event.location}` : '';
    const source = event.source === 'outlook' ? 'Outlook · ' : event.source === 'web' ? 'Familien-Webkalender · ' : '';
    return `${source}${when}${where}`;
  }

  type SearchResultItem = {
    kind: 'event' | 'todo';
    key: string;
    title: string;
    subtitle: string;
    meta: string;
    rank: number;
    timestamp: number;
    event?: EventDto;
    todo?: TodoItemDto;
  };

  function scoreTokens(haystack: string, tokens: string[]) {
    if (tokens.length === 0) return 0;
    let score = 0;
    for (const token of tokens) {
      const idx = haystack.indexOf(token);
      if (idx < 0) return -1;
      score += idx === 0 ? 16 : idx < 30 ? 10 : 6;
      score += Math.min(8, token.length);
    }
    return score;
  }

  $: searchTokens = tokenizeSearch(searchQuery);
  $: monthScopeRange = monthSearchRange();
  $: currentMonthEvents = (events ?? []).filter((event) => overlapsRange(event.startAt, event.endAt, monthScopeRange.start, monthScopeRange.end));
  $: searchEventSource = searchScope === 'global'
    ? mergeEventIndexes(globalSearchEvents, events ?? [])
    : mergeEventIndexes(monthSearchEvents, currentMonthEvents);
  $: searchTodoSource = searchScope === 'global'
    ? todosIndex
    : todosIndex.filter((todo) => overlapsRange(todo.startAt ?? todo.dueAt, todo.dueAt ?? todo.startAt, monthScopeRange.start, monthScopeRange.end));

  $: searchResults = (() => {
    if (searchTokens.length === 0) return [] as SearchResultItem[];
    const out: SearchResultItem[] = [];

    for (const event of searchEventSource) {
      const persons = event.persons && event.persons.length > 0
        ? event.persons.map((p) => p.name).join(' ')
        : event.person?.name || '';
      const haystack = normalizeForSearch([
        event.title,
        event.description,
        event.location,
        event.tag?.name,
        persons,
        formatDateLabel(event.startAt)
      ].join(' '));
      const tokenScore = scoreTokens(haystack, searchTokens);
      if (tokenScore < 0) continue;

      const startTs = new Date(event.startAt).getTime();
      const isUpcoming = Number.isFinite(startTs) && startTs >= Date.now();
      const rank = tokenScore + (isUpcoming ? 8 : 0);

      out.push({
        kind: 'event',
        key: `event:${event.occurrenceId ?? `${event.id}:${event.startAt}`}`,
        title: event.title,
        subtitle: event.description || event.location || '',
        meta: formatEventMeta(event),
        rank,
        timestamp: Number.isFinite(startTs) ? startTs : 0,
        event
      });
    }

    for (const todo of searchTodoSource) {
      const haystack = normalizeForSearch([
        todo.title,
        todo.bodyPreview,
        todo.connectionLabel,
        todo.listId,
        formatDateLabel(todo.dueAt)
      ].join(' '));
      const tokenScore = scoreTokens(haystack, searchTokens);
      if (tokenScore < 0) continue;

      const dueTs = todo.dueAt ? new Date(todo.dueAt).getTime() : 0;
      const rank = tokenScore + (todo.completed ? 0 : 5);

      out.push({
        kind: 'todo',
        key: `todo:${todo.connectionId}:${todo.listId}:${todo.taskId}`,
        title: todo.title,
        subtitle: todo.bodyPreview || '',
        meta: formatTodoMeta(todo),
        rank,
        timestamp: Number.isFinite(dueTs) ? dueTs : 0,
        todo
      });
    }

    return out
      .sort((a, b) => {
        if (b.rank !== a.rank) return b.rank - a.rank;
        const aTs = a.timestamp || Number.POSITIVE_INFINITY;
        const bTs = b.timestamp || Number.POSITIVE_INFINITY;
        return aTs - bTs;
      })
      .slice(0, SEARCH_MAX_RESULTS);
  })();

  function onSelectSearchResult(item: SearchResultItem) {
    if (item.kind === 'event' && item.event) {
      const start = new Date(item.event.startAt);
      if (!Number.isNaN(start.getTime())) onSelectDate?.(start);
      onEdit(item.event);
    } else if (item.kind === 'todo' && item.todo) {
      selectedTodo = item.todo;
      const due = new Date(item.todo.dueAt ?? '');
      if (!Number.isNaN(due.getTime())) onSelectDate?.(due);
    }
    closeSearch();
  }

  function onSearchKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      closeSearch();
      return;
    }
    if (e.key === 'Enter' && searchResults.length > 0) {
      e.preventDefault();
      onSelectSearchResult(searchResults[0]);
    }
  }

  onDestroy(() => {
    if (hideTimer) clearTimeout(hideTimer);
  });

  $: dayStart = startOfDay(selectedDate);
  $: dayEnd = endOfDay(selectedDate);

  const hexRe = /^#[0-9a-fA-F]{6}$/;
  function isHexColor(value: unknown): value is string {
    return typeof value === 'string' && hexRe.test(value);
  }

  function dateKeyLocal(d: Date) {
    return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
  }

  $: dayHolidays = holidays
    .filter((h) => {
      const hd = new Date(`${h.date}T00:00:00`);
      return dateKeyLocal(hd) === dateKeyLocal(selectedDate);
    })
    .slice()
    .sort((a, b) => a.title.localeCompare(b.title));

  $: dayEvents = events
    .filter((e) => {
      const s = new Date(e.startAt);
      const end = e.endAt ? new Date(e.endAt) : null;

      // If no end time is set, treat event as point-in-time on its start day only.
      if (!end) return s >= dayStart && s <= dayEnd;

      // Otherwise include if it overlaps the selected day.
      return s <= dayEnd && end >= dayStart;
    })
    .sort((a, b) => new Date(a.startAt).getTime() - new Date(b.startAt).getTime());

  function sameDayLocal(a: Date, b: Date) {
    return dateKeyLocal(a) === dateKeyLocal(b);
  }

  $: daySuggestions = (suggestions ?? []).filter((s) => sameDayLocal(s.date, selectedDate));

  $: hasAnyItems = dayEvents.length > 0 || dayHolidays.length > 0 || daySuggestions.length > 0;
  $: nextAvailable = isToday && !hasAnyItems
    ? events.filter(e => Date.parse(e.startAt) > dayEnd.getTime()).sort((a,b) => Date.parse(a.startAt)-Date.parse(b.startAt))[0] : null;

  function fmtTime(iso: string) {
    const d = new Date(iso);
    return d.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' });
  }

  function fmtTimeRange(startIso: string, endIso: string | null) {
    const start = fmtTime(startIso);
    if (endIso) return `${start} – ${fmtTime(endIso)}`;
    return `${start} Uhr`;
  }

  function fmtHHMMRange(startHHMM: string, endHHMM?: string) {
    if (!startHHMM) return '';
    if (endHHMM) return `${startHHMM} – ${endHHMM}`;
    return `${startHHMM} Uhr`;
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

  function yyyymmddLocal(d: Date) {
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
  }

  function isMultiDayEvent(e: EventDto) {
    if (!e.endAt) return false;
    const s = new Date(e.startAt);
    const end = new Date(e.endAt);
    return yyyymmddLocal(s) !== yyyymmddLocal(end);
  }

  function fmtDateRange(e: EventDto) {
    if (!e.endAt) return '';
    const s = new Date(e.startAt);
    const end = new Date(e.endAt);
    return `${formatGermanShortDate(s)} – ${formatGermanShortDate(end)}`;
  }
</script>



<!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
<div class="agenda" class:actions-open={actionsExpanded} on:click={agendaClick} on:keydown={agendaEscape}>
  <header>
    <div class="agenda-title">
      {#if isToday}<span class="today-label">Heute</span>{/if}
      <h2>{header}</h2>
    </div>
    <span class="count">{dayEvents.length} {dayEvents.length === 1 ? 'Termin' : 'Termine'}</span>
    <button class="agenda-toggle" bind:this={actionToggle} type="button" aria-controls="day-agenda-actions"
      aria-expanded={actionsExpanded} aria-disabled={allowVoice && voiceActive}
      aria-label={actionsExpanded ? 'Agenda-Aktionen ausblenden' : 'Agenda-Aktionen einblenden'}
      on:click|stopPropagation={toggleActions}><span><Ellipsis size={18}/></span></button>
  </header>
  <div class="agenda-list hover-scroll">
    {#each dayHolidays as h (h.date + h.title)}
      <div class="entry"><i class="stripe"></i><span class="when">Ganztägig</span><div><strong>{h.title}</strong><small>Feiertag</small></div></div>
    {/each}
    {#each dayEvents as e}
      {@const ps = e.persons?.length ? e.persons : e.person ? [e.person] : []}
      {@const color = e.tag?.color ?? ps[0]?.color}
      {@const live = isToday && !e.allDay && e.endAt && Date.parse(e.startAt) <= now.getTime() && Date.parse(e.endAt) > now.getTime()}
      {@const details = [isMultiDayEvent(e) ? fmtDateRange(e) : null, e.location, e.tag?.name, ps.map(p=>p.name).join(', '), e.source === 'outlook' ? 'Outlook' : null].filter(Boolean).join(' · ')}
      <button type="button" class="entry" aria-label={e.source === 'outlook' ? e.title + ' - Outlook' : e.title} on:click|stopPropagation={() => onEdit(e)}>
        <i class={'stripe ' + (dotBg[color as TagColorKey] ?? '')} style:background-color={isHexColor(color) ? color : undefined}></i>
        <span class="when">{e.allDay ? 'Ganztägig' : fmtTimeRange(e.startAt,e.endAt)}
          {#if live}<em>Jetzt</em>{/if}
        </span>
        <div class="entry-detail"><strong>{e.title} {#if e.recurrence?.freq}<Repeat2 size={14} aria-label="Wiederholung"/>{/if}</strong>{#if details}<small>{#if e.location}<MapPin size={14} aria-hidden="true"/>{/if}<span>{details}</span></small>{/if}</div>
        <span class="entry-more" aria-hidden="true"><EllipsisVertical size={18}/></span>
      </button>
    {/each}
    {#each daySuggestions as s (s.suggestionKey)}
      <div class="suggestion-row">
        <button type="button" class="entry suggested" aria-label={'Vorschlag übernehmen: ' + s.title} on:click|stopPropagation={() => onCreateFromSuggestion?.(s)}>
          <i class="stripe"></i><span class="when">{s.allDay ? 'Ganztägig' : fmtHHMMRange(s.startTime ?? '',s.endTime)}</span>
          <div class="entry-detail"><strong>{s.title}</strong><small>{['Vorschlag',s.location,s.tag?.name,(s.persons?.length ? s.persons : s.person ? [s.person] : []).map(p=>p.name).join(', ')].filter(Boolean).join(' · ')}</small></div>
        </button>
        <button type="button" class="dismiss" aria-label="Vorschlag ignorieren" on:click|stopPropagation={() => onDismissSuggestion?.(s)}><X size={18}/></button>
      </div>
    {/each}
    {#if !hasAnyItems}
      <p class="empty">Für diesen Tag sind keine Termine eingetragen.</p>
      {#if nextAvailable}<button type="button" class="entry" on:click|stopPropagation={() => onSelectDate?.(new Date(nextAvailable.startAt))}>
        <i class="stripe"></i><span class="when">Als Nächstes</span><div><strong>{nextAvailable.title}</strong><small>{formatGermanShortDate(new Date(nextAvailable.startAt))}</small></div>
      </button>{/if}
    {/if}
  </div>
  <div class="agenda-actions" data-today-actions data-expanded={actionsExpanded} id="day-agenda-actions"
    role="group" aria-label="Agenda-Aktionen" aria-hidden={!actionsExpanded} inert={!actionsExpanded}
    bind:this={actionGroup} on:focusin={() => actionsFocused = true}
    on:focusout={(event) => actionsFocused = event.relatedTarget instanceof Node && actionGroup.contains(event.relatedTarget)}>
    <div class="action-stack">
      <button type="button" aria-label="Suche" title="Termine und Aufgaben suchen" on:click|stopPropagation={openSearch}><Search size={22}/></button>
      <button type="button" class="dashbo-primary" aria-label="Neuen Termin" title="Neuen Termin" on:click|stopPropagation={open}><Plus size={24}/></button>
      {#if allowVoice}<div bind:this={voiceAnchor}></div>{/if}
    </div>
  </div>
</div>

{#if searchOpen}
  <SideSheet title="Termine und Aufgaben suchen" icon="search" onClose={closeSearch} {tone}>
    <div class="sheet-form">
      <label><span class="sheet-label">Suchbegriff</span>
        <input type="search" class="w-full px-3" bind:this={searchInputEl} bind:value={searchQuery} on:keydown={onSearchKeydown} data-sheet-focus placeholder="Titel, Person, Ort …" />
      </label>
      <div role="group" aria-label="Suchbereich" class="flex gap-2">
        {#each ['global', 'month'] as scope}
          <button type="button" class="rounded-control border px-3 py-1.5 text-sm {scope === searchScope ? 'border-emerald-300/50 bg-emerald-300/10 text-emerald-200' : 'border-white/15 text-white/65'}" aria-pressed={searchScope === scope} on:click={() => setSearchScope(scope === 'global' ? 'global' : 'month')}>{scope === 'global' ? 'Alle Termine' : 'Aktueller Monat'}</button>
        {/each}
      </div>
      {#if searchBusy}<p class="text-sm text-white/60" role="status">Suche wird geladen…</p>{/if}
      {#if searchError}<p class="text-sm text-rose-300" role="alert">{searchError}</p>{/if}
      {#if searchTokens.length && !searchResults.length && !searchBusy}<p class="text-sm text-white/60">Keine Treffer für „{searchQuery.trim()}“.</p>{/if}
      <div class="grid gap-1">
        {#each searchResults as item (item.key)}
          <button type="button" class="flex items-start gap-3 text-left rounded-xl px-2 py-3 hover:bg-white/10" on:click={() => onSelectSearchResult(item)}>
            <span class="mt-0.5 text-emerald-200"><SheetIcon name={item.kind === 'event' ? 'calendar' : 'task'} size={18}/></span>
            <span class="min-w-0"><span class="block font-medium break-words">{item.title}</span>
              {#if item.subtitle}<span class="block text-xs text-white/65 line-clamp-2">{item.subtitle}</span>{/if}
              <span class="block text-xs text-white/50">{item.meta}</span>
            </span>
          </button>
        {/each}
      </div>
    </div>
  </SideSheet>
{/if}
{#if selectedTodo}
  <TodoModal open mode="edit" item={selectedTodo} {tone} onClose={() => selectedTodo = null} onSaved={() => window.dispatchEvent(new Event('todos-changed'))} />
{/if}

<style>
  .agenda {min-height:0;display:grid;grid-template:auto minmax(0,1fr) / minmax(0,1fr) 0px;column-gap:0;position:relative;}
  .agenda.actions-open {grid-template-columns:minmax(0,1fr) 60px;column-gap:12px;}
  header {grid-area:1/1;display:flex;align-items:center;gap:8px;min-width:0;}
  .agenda-title {display:flex;align-items:baseline;gap:9px;min-width:0;flex:1;flex-wrap:wrap;}
  h2 {margin:0;font-size:clamp(.98rem,1.35vw,1.3rem);font-weight:600;letter-spacing:-.02em;line-height:1.15;}
  .today-label {font-size:.76rem;font-weight:650;color:var(--hub-highlight);}
  .count,.when,.empty,.entry small {font-size:.8rem;color:var(--hub-muted);font-weight:450;}
  .agenda-toggle,.agenda-actions button,.dismiss {display:grid;place-items:center;min-width:60px;min-height:60px;border-radius:12px;}
  .agenda-toggle span {display:grid;place-items:center;width:40px;height:40px;border-radius:10px;}
  .agenda-toggle:focus-visible {outline:none;}
  .agenda-toggle:focus-visible span {outline:2px solid var(--hub-highlight);outline-offset:2px;}
  .agenda-toggle:hover span,.agenda-toggle[aria-expanded=true] span,.agenda-actions button:not(.dashbo-primary) {background:var(--hub-hover);}
  .agenda-actions {grid-area:1/2 / 3/3;place-self:center end;width:60px;display:grid;grid-template-rows:0fr;opacity:0;visibility:hidden;}
  .agenda-actions[data-expanded=true] {grid-template-rows:1fr;opacity:1;visibility:visible;}
  .action-stack {min-height:0;overflow:clip;overflow-clip-margin:5px;display:grid;align-content:center;justify-items:center;gap:4px;}
  @media (prefers-reduced-motion:no-preference) {
    .agenda {--agenda-motion:220ms cubic-bezier(.2,.7,.25,1);transition:grid-template-columns var(--agenda-motion),column-gap var(--agenda-motion);}
    .agenda-actions {transform:translateX(6px);transition:grid-template-rows var(--agenda-motion),transform var(--agenda-motion),opacity 160ms ease,visibility 0s 220ms;}
    .agenda-actions[data-expanded=true] {transform:none;transition-delay:0s;}
    .agenda-toggle span {transition:background-color 160ms ease;}
  }
  .agenda-actions :global(.voice-anchor),.agenda-actions :global(.surface:not(.floating)) {width:60px;height:60px;}
  .agenda-list {grid-area:2/1;min-height:0;overflow:auto;overscroll-behavior:contain;display:flex;flex-direction:column;gap:6px;scrollbar-width:thin;scrollbar-gutter:auto;}
  .entry {width:100%;display:grid;grid-template-columns:4px clamp(76px,9vw,140px) minmax(0,1fr) auto;gap:clamp(7px,1vw,18px);align-items:center;text-align:left;min-height:64px;flex:none;padding:8px 12px;background:var(--hub-hover);border:1px solid var(--hub-line);border-radius:11px;}
  .entry-more {display:grid;place-items:center;width:32px;height:32px;color:var(--hub-muted);}
  button.entry:hover,.dismiss:hover {background:var(--hub-active);}
  .stripe {width:4px;height:100%;min-height:28px;border-radius:4px;}
  .stripe:not([class*="bg-"]) {background-color:var(--hub-highlight);}
  .entry strong {display:block;font-size:1rem;font-weight:600;letter-spacing:-.013em;overflow-wrap:anywhere;}
  .entry strong :global(svg) {display:inline;vertical-align:middle;}
  .entry small {display:flex;align-items:center;gap:6px;line-height:1.35;margin-top:4px;overflow-wrap:anywhere;}
  .entry small :global(svg) {flex:none;}
  .when {font-variant-numeric:tabular-nums;}
  .when em {display:block;color:var(--hub-highlight);font-style:normal;font-weight:650;}
  .empty {padding:8px 0;}
  .suggestion-row {display:flex;gap:4px;align-items:stretch;}
  .suggested {border-style:dashed;}
  @media(max-width:600px){.agenda.actions-open {column-gap:5px;} .count {display:none;} .entry {grid-template-columns:3px minmax(60px,.6fr) minmax(0,1fr) auto;padding:7px;gap:5px;} .agenda-title {gap:4px;}}
</style>
