<script lang="ts">
  import type { EventDto, HolidayDto, TagColorKey } from '$lib/api';
  import { fetchEvents, fetchTodos, type TodoItemDto } from '$lib/api';
  import type { DashboardSuggestionDto } from '$lib/components/CalendarMonth.svelte';
  import { fade, fly } from 'svelte/transition';
  import { onDestroy } from 'svelte';
  import { formatGermanShortDate, sameDay, startOfDay, endOfDay } from '$lib/date';

  import SideSheet from './SideSheet.svelte';
  import TodoModal from './TodoModal.svelte';
  import SheetIcon from './SheetIcon.svelte';
  import VoiceAssistant from './VoiceAssistant.svelte';

  export let selectedDate: Date;
  export let allowVoice = false;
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
  let voiceActive = false;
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
  const TODOS_INDEX_TTL_MS = 60_000;
  const SEARCH_EVENTS_TTL_MS = 5 * 60_000;
  const GLOBAL_SEARCH_PAST_YEARS = 5;
  const GLOBAL_SEARCH_FUTURE_YEARS = 5;
  const SEARCH_MAX_RESULTS = 60;

  $: searchBusy = todosSearchBusy || eventSearchBusy;

  $: isToday = sameDay(selectedDate, new Date());
  $: header = isToday ? 'HEUTE' : formatGermanShortDate(selectedDate);

  function open() {
    onCreate();
  }

  function activatePanel() {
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
    if (fresh || todosSearchBusy) return;

    todosSearchBusy = true;
    searchError = null;
    try {
      const data = await fetchTodos();
      todosIndex = Array.isArray(data?.items) ? data.items : [];
      todosLoadedAt = Date.now();
    } catch (e: any) {
      searchError = e?.message ? String(e.message) : 'Todos konnten nicht geladen werden.';
    } finally {
      todosSearchBusy = false;
    }
  }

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

  function fmtTime(iso: string) {
    const d = new Date(iso);
    return d.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' });
  }

  function fmtTimeRange(startIso: string, endIso: string | null) {
    const start = fmtTime(startIso);
    if (endIso) return `${start} - ${fmtTime(endIso)} Uhr`;
    return `${start} Uhr`;
  }

  function fmtHHMMRange(startHHMM: string, endHHMM?: string) {
    if (!startHHMM) return '';
    if (endHHMM) return `${startHHMM} - ${endHHMM} Uhr`;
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

  const textFg: Record<TagColorKey, string> = {
    fuchsia: 'text-fuchsia-300',
    cyan: 'text-cyan-300',
    emerald: 'text-emerald-300',
    amber: 'text-amber-200',
    rose: 'text-rose-300',
    violet: 'text-violet-300',
    sky: 'text-sky-300',
    lime: 'text-lime-300'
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
<div class="h-full flex flex-col min-h-0 px-6 md:px-8 py-3" on:click={agendaClick} on:keydown={agendaEscape}>
  <div class="flex items-end justify-between gap-6 shrink-0">
    <div class="agenda-heading">
    <div class="grid">
      {#key header}
        <div
          class="text-2xl md:text-3xl font-semibold tracking-wide col-start-1 row-start-1"
          in:fly={{ y: 8, duration: 140 }}
          out:fade={{ duration: 120 }}
        >
          {header}
        </div>
      {/key}
    </div>
    <button class="agenda-toggle" type="button" bind:this={actionToggle}
      aria-controls="day-agenda-actions" aria-expanded={actionsExpanded} aria-disabled={allowVoice && voiceActive}
      aria-label={actionsExpanded ? 'Agenda-Aktionen ausblenden' : 'Agenda-Aktionen einblenden'}
      title={voiceActive ? 'Die Sprachsteuerung ist aktiv' : actionsExpanded ? 'Aktionen ausblenden' : 'Aktionen einblenden'}
      on:click|stopPropagation={toggleActions}>
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 15 6-6 6 6"/></svg>
    </button>
    </div>

      <div class="agenda-actions fixed right-6 bottom-6 z-40 grid items-center justify-items-end gap-2" data-today-actions data-expanded={actionsExpanded}
        id="day-agenda-actions" role="group" aria-label="Agenda-Aktionen" aria-hidden={!actionsExpanded} inert={!actionsExpanded}
        bind:this={actionGroup} on:focusin={() => actionsFocused = true}
        on:focusout={(event) => actionsFocused = event.relatedTarget instanceof Node && actionGroup.contains(event.relatedTarget)}>
        <button
          type="button"
          class="col-start-2 row-start-1 h-14 w-14 rounded-2xl bg-white/10 hover:bg-white/15 active:bg-white/20 active:scale-95 backdrop-blur-md transition-all duration-150 grid place-items-center"
          aria-label="Suche"
          title="Termine und Todos suchen"
          on:click|stopPropagation={openSearch}
        >
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="11" cy="11" r="8"></circle>
            <line x1="21" y1="21" x2="16.65" y2="16.65"></line>
          </svg>
        </button>
        <button
          type="button"
          class="col-start-2 row-start-2 dashbo-primary h-14 w-14 rounded-2xl active:scale-95 backdrop-blur-md text-3xl font-semibold transition-all duration-150"
          aria-label="Neuen Termin"
          on:click|stopPropagation={open}
        >
          +
        </button>
        {#if allowVoice}<div class="col-start-1 row-start-3"><VoiceAssistant bind:active={voiceActive} selectedDay={yyyymmddLocal(selectedDate)} onActivity={activatePanel} /></div>{/if}
        <a
          href="/settings"
          class="col-start-2 row-start-3 h-14 w-14 rounded-2xl bg-white/10 hover:bg-white/15 active:bg-white/20 active:scale-95 backdrop-blur-md transition-all duration-150 grid place-items-center"
          aria-label="Settings"
          on:click|stopPropagation
        >
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z" />
          </svg>
        </a>
      </div>
  </div>

  <div class="mt-2 flex-1 min-h-0 overflow-hidden">
    <div class="grid h-full">
      {#key selectedDate.toDateString()}
        <div class="col-start-1 row-start-1 h-full" in:fade={{ duration: 180 }} out:fade={{ duration: 160 }}>
          <div class="hover-scroll h-full overflow-y-auto pr-1">
            {#if !hasAnyItems}
              <div class="text-white/60 text-sm">Keine Termine.</div>
            {:else}
              <div class="flex flex-wrap gap-x-6 gap-y-2 items-start">
                {#each daySuggestions as s (s.suggestionKey)}
                  {@const ps = s.persons && s.persons.length > 0 ? s.persons : s.person ? [s.person] : []}
                  <div class="relative group/sugg" in:fly={{ y: 4, duration: 120 }}>
                    <button
                      type="button"
                      class="flex items-center gap-2 max-w-full px-3 py-2 pr-10 rounded-2xl border border-dashed border-violet-400/40 bg-violet-500/10 text-left hover:bg-violet-500/15 active:bg-violet-500/20 transition"
                      on:click|stopPropagation={() => onCreateFromSuggestion?.(s)}
                      aria-label="Vorschlag übernehmen"
                    >
                      <div class="h-3 w-3 rounded-full border border-dashed border-violet-300/70 shrink-0"></div>
                      <div class="min-w-0">
                        <div class="flex items-center gap-2 min-w-0">
                          <div class="text-base md:text-lg font-semibold leading-tight truncate">{s.title}</div>
                          <div class="shrink-0 text-[11px] px-2 py-0.5 rounded-full bg-violet-500/15 text-violet-200/90 border border-violet-400/30 font-semibold">Vorschlag</div>
                        </div>
                        <div class="text-white/50 text-xs leading-tight">
                          {#if s.allDay}
                            Ganztägig
                          {:else if s.startTime}
                            {fmtHHMMRange(s.startTime, s.endTime)}
                          {:else}
                            Uhrzeit wie üblich
                          {/if}
                          {#if s.location} · {s.location}{/if}
                          {#if s.tag} · {s.tag.name}{/if}
                          {#if ps.length > 0}
                            {' · '}
                            {#each ps as p, i (p.id)}
                              {#if i > 0}, {/if}
                              <span class={`${textFg[p.color as TagColorKey] ?? 'text-white/70'} font-medium`}>{p.name}</span>
                            {/each}
                          {/if}
                        </div>
                      </div>
                    </button>
                    <!-- Dismiss button -->
                    <button
                      type="button"
                      class="absolute top-1/2 -translate-y-1/2 right-2 h-6 w-6 rounded-full bg-white/5 hover:bg-red-500/20 active:bg-red-500/30 transition flex items-center justify-center text-white/40 hover:text-red-400 opacity-0 group-hover/sugg:opacity-100"
                      on:click|stopPropagation={() => onDismissSuggestion?.(s)}
                      aria-label="Vorschlag ignorieren"
                      title="Ignorieren"
                    >
                      <svg class="w-3.5 h-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.5">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M6 18L18 6M6 6l12 12" />
                      </svg>
                    </button>
                  </div>
                {/each}

                {#each dayHolidays as h (h.date + ':' + h.title)}
                  <div class="flex items-center gap-2 max-w-full" in:fly={{ y: 4, duration: 120 }}>
                    <div class="h-3 w-3 rounded-full border border-white/50 shrink-0"></div>
                    <div class="min-w-0">
                      <div class="text-base md:text-lg font-semibold leading-tight truncate">{h.title}</div>
                      <div class="text-white/50 text-xs leading-tight">Feiertag · Ganztägig</div>
                    </div>
                  </div>
                {/each}

                {#each dayEvents as e}
                  {@const isOutlook = e.source === 'outlook'}
                  {@const ps = e.persons && e.persons.length > 0 ? e.persons : e.person ? [e.person] : []}
                  {@const p0 = ps[0]}
                  <button
                    type="button"
                    class={`flex items-center gap-2 max-w-full text-left relative rounded-xl px-3 py-1.5 transition ${
                      isOutlook
                        ? 'border border-cyan-300/25 bg-cyan-500/10 cursor-default hover:bg-cyan-500/14'
                        : 'hover:bg-white/5 active:bg-white/10'
                    }`}
                    title={isOutlook ? 'Aus Outlook synchronisiert' : e.source === 'web' ? 'Termin im Familien-Webkalender bearbeiten' : 'Termin bearbeiten'}
                    aria-label={isOutlook ? `${e.title} - Outlook` : e.title}
                    on:click|stopPropagation={() => onEdit(e)}
                    in:fly={{ y: 4, duration: 120 }}
                  >
                    <div
                      class={`h-3 w-3 rounded-full shrink-0 ${
                        e.tag
                          ? isHexColor(e.tag.color)
                            ? 'bg-transparent'
                            : dotBg[e.tag.color as TagColorKey] ?? 'bg-white/25'
                          : p0
                            ? dotBg[p0.color as TagColorKey] ?? 'bg-white/25'
                            : 'bg-white/25'
                      }`}
                      style={e.tag && isHexColor(e.tag.color) ? `background-color: ${e.tag.color}` : ''}
                    ></div>
                    <div class="min-w-0 relative">
                      <div>
                        <div class="flex items-center gap-1.5 min-w-0">
                          <span class="text-base md:text-lg font-semibold leading-tight truncate">{e.title}</span>
                          {#if isOutlook}
                            <span class="shrink-0 inline-flex items-center gap-1 rounded-full border border-cyan-300/30 bg-cyan-400/10 px-1.5 py-0.5 text-[10px] font-semibold leading-none text-cyan-100/90">
                              <svg class="h-3 w-3" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <rect x="3" y="11" width="18" height="10" rx="2" />
                                <path d="M7 11V7a5 5 0 0 1 10 0v4" />
                              </svg>
                              Outlook
                            </span>
                          {/if}
                          {#if e.recurrence?.freq}
                            <svg
                              class="shrink-0 text-white/50"
                              width="14"
                              height="14"
                              viewBox="0 0 24 24"
                              fill="none"
                              stroke="currentColor"
                              stroke-width="2"
                              stroke-linecap="round"
                              stroke-linejoin="round"
                              aria-label="Wiederholung"
                            >
                              <path d="M21 12a9 9 0 1 1-3-6.7" />
                              <path d="M21 3v6h-6" />
                            </svg>
                          {/if}
                        </div>

                        <div class="text-white/50 text-xs leading-tight">{#if isMultiDayEvent(e)}{fmtDateRange(e)} · {/if}{#if e.allDay}Ganztägig{:else}{fmtTimeRange(e.startAt, e.endAt)}{/if}{#if e.location} · {e.location}{/if}{#if e.tag} · {e.tag.name}{/if}{#if ps.length > 0} · {#each ps as p, i (p.id)}{#if i > 0},{/if}<span class={`${textFg[p.color as TagColorKey] ?? 'text-white/70'} font-medium ${i > 0 ? 'pl-0.5' : ''}`}>{p.name}</span>{/each}{/if}</div>
                      </div>
                    </div>
                  </button>
                {/each}
              </div>
            {/if}
          </div>
        </div>
      {/key}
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
  <TodoModal open mode="edit" item={selectedTodo} {tone} onClose={() => selectedTodo = null} onSaved={() => {void ensureTodosLoaded(true); window.dispatchEvent(new CustomEvent('todos-changed'));}} />
{/if}

<style>
  .agenda-heading { display:flex; align-items:center; gap:2px; }
  .agenda-toggle { display:grid; place-items:center; width:44px; height:44px; padding:0; border-radius:50%; color:inherit; touch-action:manipulation; }
  .agenda-toggle svg { width:25px; height:25px; padding:2px; border-radius:50%; background:color-mix(in srgb,currentColor 10%,transparent); opacity:.78; transition:transform 180ms ease, opacity 150ms ease; }
  .agenda-toggle[aria-expanded=true] svg { transform:rotate(180deg); }
  .agenda-toggle[aria-disabled=true] svg { opacity:.42; }
  .agenda-toggle:not([aria-disabled=true]):hover svg, .agenda-toggle:focus-visible svg { opacity:1; }
  .agenda-toggle:focus-visible { outline:2px solid currentColor; outline-offset:-4px; }
  .agenda-actions { opacity:0; visibility:hidden; transform:translateY(6px); pointer-events:none; transition:opacity 180ms ease, transform 180ms ease, visibility 0s linear 180ms; }
  .agenda-actions[data-expanded=true] { opacity:1; visibility:visible; transform:none; transition-delay:0s; }
  .agenda-actions[data-expanded=true] > button,
  .agenda-actions[data-expanded=true] > a,
  .agenda-actions[data-expanded=true] > div { pointer-events:auto; }
  @media (prefers-reduced-motion: reduce) {
    .agenda-actions, .agenda-actions[data-expanded=true], .agenda-toggle svg { transform:none; transition:none; }
  }
</style>
