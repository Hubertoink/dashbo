<script lang="ts">
  import DeleteEventSheet from './DeleteEventSheet.svelte';
  import SheetIcon from './SheetIcon.svelte';
  import SideSheet from './SideSheet.svelte';
  import EventTodoToggle from './EventTodoToggle.svelte';
  import EventCalendarField from './EventCalendarField.svelte';
  import EventSheetFields from './EventSheetFields.svelte';
  import {
    createEvent,
    createTodo,
    deleteEvent,
    fetchTodos,
    updateEvent,
    type OutlookConnectionDto,
    type EventDto,
    type PersonDto,
    type TagDto,
    type TagColorKey
  } from '$lib/api';
  import { fade } from 'svelte/transition';
  import { draftNotice, preferredTaskSource, SUPER_PRODUCTIVITY_ID, taskSources } from '$lib/taskSources';
  import { pushToast } from '$lib/stores/toast';

  export let open: boolean;
  export let minimal = false;
  export let tone: 'light' | 'dark' = 'light';
  export let selectedDate: Date;
  export let onClose: () => void;
  export let onCreated: () => void;
  export let eventToEdit: EventDto | null = null;
  export let editScope: 'series' | 'occurrence' = 'series';
  export let occurrenceStartAt: string | null = null;
  export let outlookConnected = false;
  export let todoEnabled = true;
  export let prefill:
    | {
        title?: string;
        description?: string | null;
        location?: string | null;
        allDay?: boolean;
        startTime?: string;
        endTime?: string;
        webCalendarId?: number;
        tagId?: number | null;
        personIds?: number[];
      }
    | null = null;
  export let prefillKey: string | null = null;

  let webCalendarId: number | null = null;
  let calendarReady = false;
  let eventError = '';
  let title = '';
  let description = '';
  let location = '';
  let allDay = false;
  let startDateStr = '';
  let endDateStr = '';
  let startTime = '12:00';
  let endTime = '';
  let tagId: number | null = null;
  let personIds: number[] = [];
  let recurrence: 'weekly' | 'monthly' | null = null;
  let saving = false;

  // Optional ToDos created alongside the event (new events only)
  let todoError: string | null = null;
  let todoSectionOpen = false;
  let todoText = '';
  let todoSaving = false;
  let todoDueDateStr = '';
  let todoDueAutofill = true;

  let outlookConnections: OutlookConnectionDto[] = [];
  let todoListName = 'Dashbo';
  let todoListNames: string[] = [];
  let todoSelectedConnectionId: number | null = null;
  let todoSelectedListName = '';
  let todoAccountMenuOpen = false;

  const DASHBO_TODO_CONNECTION_ID = -1;
  const DASHBO_TODO_ACCOUNT = { id: DASHBO_TODO_CONNECTION_ID, label: 'Dashbo', email: null, color: 'emerald' } as const;

  type TodoAccount = { id: number; label: string; email: string | null; color?: string };

  $: todoAccounts = [
    DASHBO_TODO_ACCOUNT,
    ...(outlookConnections ?? []).map((c) => ({
      id: c.id,
      label: outlookConnectionLabel(c),
      email: c.email || null,
      color: c.color
    }))
  ] satisfies TodoAccount[];

  $: selectedTodoConnection =
    todoSelectedConnectionId != null ? todoAccounts.find((c) => c.id === todoSelectedConnectionId) ?? null : null;

  let prefilledForEventId: number | null = null;
  let prefilledForKey: string | null = null;

  let tags: TagDto[] = [];

  let persons: PersonDto[] = [];

  let todoLoadedForOpen = false;

  let showDeleteConfirm = false;

  let prevOpen = false;

  const tagBg: Record<TagColorKey, string> = {
    fuchsia: 'bg-fuchsia-500',
    cyan: 'bg-cyan-400',
    emerald: 'bg-emerald-400',
    amber: 'bg-amber-400',
    rose: 'bg-rose-400',
    violet: 'bg-violet-400',
    sky: 'bg-sky-400',
    lime: 'bg-lime-400'
  };

  const personOutline: Record<TagColorKey, string> = {
    fuchsia: 'border-fuchsia-400/40 text-fuchsia-200/90',
    cyan: 'border-cyan-400/40 text-cyan-200/90',
    emerald: 'border-emerald-400/40 text-emerald-200/90',
    amber: 'border-amber-400/40 text-amber-200/90',
    rose: 'border-rose-400/40 text-rose-200/90',
    violet: 'border-violet-400/40 text-violet-200/90',
    sky: 'border-sky-400/40 text-sky-200/90',
    lime: 'border-lime-400/40 text-lime-200/90'
  };

  const personSelected: Record<TagColorKey, string> = {
    fuchsia: 'bg-fuchsia-500/15 border-fuchsia-400/70 text-fuchsia-200',
    cyan: 'bg-cyan-400/15 border-cyan-400/70 text-cyan-200',
    emerald: 'bg-emerald-400/15 border-emerald-400/70 text-emerald-200',
    amber: 'bg-amber-400/15 border-amber-400/70 text-amber-200',
    rose: 'bg-rose-400/15 border-rose-400/70 text-rose-200',
    violet: 'bg-violet-400/15 border-violet-400/70 text-violet-200',
    sky: 'bg-sky-400/15 border-sky-400/70 text-sky-200',
    lime: 'bg-lime-400/15 border-lime-400/70 text-lime-200'
  };

  const hexRe = /^#[0-9a-fA-F]{6}$/;
  function isHexColor(value: unknown): value is string {
    return typeof value === 'string' && hexRe.test(value);
  }

  function hexToRgba(hex: string, alpha: number): string {
    const r = Number.parseInt(hex.slice(1, 3), 16);
    const g = Number.parseInt(hex.slice(3, 5), 16);
    const b = Number.parseInt(hex.slice(5, 7), 16);
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }

  function personChipStyle(color: string, selected: boolean): string {
    if (!isHexColor(color)) return '';
    const border = hexToRgba(color, selected ? 0.7 : 0.4);
    const bg = selected ? hexToRgba(color, 0.16) : 'rgba(0,0,0,0)';
    const fg = hexToRgba(color, selected ? 1 : 0.92);
    return `border-color: ${border}; background-color: ${bg}; color: ${fg};`;
  }

  async function loadTodoMeta() {
    if (!todoEnabled) return;
    try {
      const todoMeta = await fetchTodos();
      outlookConnections = await taskSources(todoMeta, outlookConnected);
      todoListName = todoMeta?.listName || 'Dashbo';
      todoListNames = Array.isArray(todoMeta?.listNames) ? todoMeta.listNames : [];

      if (todoSelectedConnectionId == null) {
        todoSelectedConnectionId = preferredTaskSource(outlookConnections);
      }
      if (!todoSelectedListName) {
        todoSelectedListName = (todoListNames && todoListNames.length > 0 ? todoListNames[0] : todoListName) || '';
      }
    } catch {
      outlookConnections = [];
      todoListName = 'Dashbo';
      todoListNames = [];

      if (todoSelectedConnectionId == null) {
        todoSelectedConnectionId = DASHBO_TODO_CONNECTION_ID;
      }
    }
  }

  $: if (open && todoEnabled && !todoLoadedForOpen) {
    todoLoadedForOpen = true;
    void loadTodoMeta();
  }

  $: if (!open) {
    calendarReady = false;
    webCalendarId = null;
    eventError = '';
    todoLoadedForOpen = false;
    showDeleteConfirm = false;
    prefilledForEventId = null;
    prefilledForKey = null;
    todoAccountMenuOpen = false;
    todoDueAutofill = true;
    todoDueDateStr = '';
  }

  function resetFormForNewEvent() {
    title = '';
    description = '';
    location = '';
    allDay = false;
    startDateStr = yyyymmddLocal(selectedDate);
    endDateStr = '';
    startTime = '12:00';
    endTime = '';
    tagId = null;
    personIds = [];
    recurrence = null;
    todoText = '';
    todoDueAutofill = true;
    todoDueDateStr = '';
    todoSaving = false;
    todoError = null;
    prefilledForEventId = null;
    showDeleteConfirm = false;
  }

  $: {
    // On opening the modal for a NEW event, ensure we don't keep stale form values
    if (open && !prevOpen && !eventToEdit) {
      resetFormForNewEvent();

      if (prefillKey && prefillKey !== prefilledForKey) {
        prefilledForKey = prefillKey;
        if (prefill?.title != null) title = prefill.title;
        if (prefill?.description != null) description = prefill.description;
        if (prefill?.location != null) location = prefill.location;
        if (typeof prefill?.allDay === 'boolean') allDay = prefill.allDay;
        if (prefill?.startTime) startTime = prefill.startTime;
        if (prefill?.endTime != null) endTime = prefill.endTime;
        if (prefill && 'tagId' in prefill) tagId = prefill.tagId ?? null;
        if (prefill?.personIds) personIds = Array.isArray(prefill.personIds) ? prefill.personIds : [];
      }
    }
    prevOpen = open;
  }

  function hhmmFromIso(iso: string) {
    const d = new Date(iso);
    return d.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' });
  }

  $: timedMultiDay = Boolean(eventToEdit && !eventToEdit.allDay && eventToEdit.endAt &&
    yyyymmddLocal(new Date(eventToEdit.startAt)) !== yyyymmddLocal(new Date(eventToEdit.endAt)));
  $: effectiveEndDate = (allDay || timedMultiDay) && endDateStr ? endDateStr : startDateStr;

  function yyyymmddLocal(d: Date) {
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
  }

  $: if (open && eventToEdit && prefilledForEventId !== eventToEdit.id) {
    prefilledForEventId = eventToEdit.id;

    title = eventToEdit.title ?? '';
    description = eventToEdit.description ?? '';
    location = eventToEdit.location ?? '';
    allDay = Boolean(eventToEdit.allDay);

    const startD = new Date(eventToEdit.startAt);
    startDateStr = yyyymmddLocal(startD);

    const endD = eventToEdit.endAt ? new Date(eventToEdit.endAt) : null;
    endDateStr = endD ? yyyymmddLocal(endD) : '';

    startTime = hhmmFromIso(eventToEdit.startAt);
    endTime = eventToEdit.endAt ? hhmmFromIso(eventToEdit.endAt) : '';
    tagId = eventToEdit.tag?.id ?? null;
    personIds = (eventToEdit.persons && eventToEdit.persons.length > 0
      ? eventToEdit.persons.map((p) => p.id)
      : eventToEdit.person
        ? [eventToEdit.person.id]
        : []) as number[];
    recurrence = editScope === 'occurrence' ? null : (eventToEdit.recurrence?.freq ?? null);

    // Do not carry ToDo input between modal opens when editing.
    todoText = '';
    todoSaving = false;
    todoError = null;
    todoAccountMenuOpen = false;
  }

  $: if (open && !eventToEdit && !startDateStr) {
    // default dates for new event
    startDateStr = yyyymmddLocal(selectedDate);
    endDateStr = '';
    allDay = false;
  }

  $: if (open && !eventToEdit && allDay && startDateStr && !endDateStr) {
    endDateStr = startDateStr;
  }

  $: if (open && !eventToEdit && !allDay && endDateStr === startDateStr) {
    endDateStr = '';
  }

  function toIsoFromDateStr(dateStr: string, hhmm: string) {
    const [y, mo, da] = dateStr.split('-').map((x) => Number(x));
    const [h, m] = hhmm.split(':').map((x) => Number(x));
    const d = new Date();
    d.setFullYear(y || 1970, (mo || 1) - 1, da || 1);
    d.setHours(h || 0, m || 0, 0, 0);
    return d.toISOString();
  }

  function endOfDayIso(dateStr: string) {
    const [y, mo, da] = dateStr.split('-').map((x) => Number(x));
    const d = new Date();
    d.setFullYear(y || 1970, (mo || 1) - 1, da || 1);
    d.setHours(23, 59, 59, 999);
    return d.toISOString();
  }

  // Use local noon to avoid timezone offsets pushing the ISO date to the previous/next day.
  function isoNoonLocalFromDateStr(dateStr: string): string {
    const [y, mo, da] = dateStr.split('-').map((x) => Number(x));
    const d = new Date();
    d.setFullYear(y || 1970, (mo || 1) - 1, da || 1);
    d.setHours(12, 0, 0, 0);
    return d.toISOString();
  }

  function parseTodos(text: string): string[] {
    return text
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter((l) => l.length > 0);
  }

  function connectionColorClass(name: string | null | undefined) {
    const n = String(name || '').toLowerCase();
    switch (n) {
      case 'cyan':
        return 'bg-cyan-700';
      case 'fuchsia':
        return 'bg-fuchsia-700';
      case 'emerald':
        return 'bg-emerald-700';
      case 'amber':
        return 'bg-amber-700';
      case 'rose':
        return 'bg-rose-700';
      case 'violet':
        return 'bg-violet-700';
      case 'sky':
        return 'bg-sky-700';
      case 'lime':
        return 'bg-lime-700';
      default:
        return 'bg-white/30';
    }
  }

  function outlookConnectionLabel(c: OutlookConnectionDto | null | undefined): string {
    if (!c) return '';
    const name = c.displayName || c.email || `Outlook ${c.id}`;
    if (c.email && c.displayName && c.displayName !== c.email) return `${c.displayName} (${c.email})`;
    return name;
  }

  function connectionLabel(c: TodoAccount): string {
    return c.label;
  }

  function togglePerson(id: number) {
    if (personIds.includes(id)) {
      personIds = personIds.filter(p => p !== id);
    } else {
      personIds = [...personIds, id];
    }
  }

  async function submit() {
    if (!title.trim() || saving || !calendarReady) return;
    eventError = '';
    saving = true;

    try {
      const startAtIso = allDay ? toIsoFromDateStr(startDateStr, '00:00') : toIsoFromDateStr(startDateStr, startTime);

      let endAtIso: string | null;
      if (allDay) {
        endAtIso = endOfDayIso(effectiveEndDate);
      } else if (endTime) {
        endAtIso = toIsoFromDateStr(effectiveEndDate, endTime);
      } else {
        endAtIso = null;
      }

      const payload = {
        title: title.trim(),
        description: description.trim() ? description.trim() : null,
        location: location.trim() ? location.trim() : null,
        startAt: startAtIso,
        endAt: endAtIso,
        allDay,
        tagId,
        personIds: personIds.length > 0 ? personIds : null,
        recurrence
      };

      if (eventToEdit) {
        const scope = editScope || 'series';
        const occ = occurrenceStartAt || eventToEdit.startAt;
        // A series row displays the selected occurrence, which can be weeks after
        // the first one. A metadata edit must leave the series anchor in storage.
        const sameSchedule = scope === 'series' && eventToEdit.recurrence && allDay === eventToEdit.allDay
          && startDateStr === yyyymmddLocal(new Date(eventToEdit.startAt))
          && (allDay || startTime === hhmmFromIso(eventToEdit.startAt))
          && effectiveEndDate === yyyymmddLocal(new Date(eventToEdit.endAt || eventToEdit.startAt))
          && (allDay || endTime === (eventToEdit.endAt ? hhmmFromIso(eventToEdit.endAt) : ''));
        await updateEvent(eventToEdit, {
          ...payload,
          ...(sameSchedule ? {startAt: undefined, endAt: undefined} : {}),
          ...(scope === 'occurrence' ? { scope, occurrenceStartAt: occ } : { scope: 'series' })
        });
      }
      else await createEvent(payload, webCalendarId);

      // Optional: create ToDos from textarea lines (also allowed when editing)
      const todoLines = todoSectionOpen && todoEnabled ? parseTodos(todoText) : [];
      if (todoLines.length > 0) {
        todoSaving = true;
        todoError = null;

        const dueAt = todoDueDateStr ? isoNoonLocalFromDateStr(todoDueDateStr) : null;
        const listName =
          todoSelectedListName ||
          (todoListNames && todoListNames.length > 0 ? todoListNames[0] : todoListName) ||
          '';
        const connectionId = todoSelectedConnectionId;

        try {
          const results = await Promise.all(
            todoLines.map((t) =>
              createTodo({
                ...(connectionId != null ? { connectionId } : {}),
                ...(listName ? { listName } : {}),
                title: t,
                description: null,
                ...(connectionId === SUPER_PRODUCTIVITY_ID ? { startAt: dueAt } : { dueAt })
              })
            )
          );
          const notice = results.map(draftNotice).find(Boolean);
          if (notice) pushToast(notice, 'info', 7000);
        } catch (e: any) {
          todoError = e?.message || 'Fehler beim Speichern der ToDos';
          pushToast(todoError || 'Aufgabe konnte nicht angelegt werden.', 'error', 7000);
          // Do not block event creation.
        } finally {
          todoSaving = false;
        }
      }

      title = '';
      description = '';
      location = '';
      allDay = false;
      startDateStr = '';
      endDateStr = '';
      startTime = '12:00';
      endTime = '';
      tagId = null;
      personIds = [];
      recurrence = null;
      todoText = '';
      todoDueAutofill = true;
      todoDueDateStr = '';
      todoSaving = false;
      todoError = null;
      todoAccountMenuOpen = false;
      prefilledForEventId = null;

      onCreated();
      onClose();
    } catch (e) {
      eventError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  async function deleteSeries() {
    if (!eventToEdit || saving) return;
    saving = true;
    try {
      await deleteEvent(eventToEdit, { scope: 'series' });
      showDeleteConfirm = false;
      prefilledForEventId = null;
      onCreated();
      onClose();
    } catch (e) {
      eventError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  async function deleteOccurrence() {
    if (!eventToEdit || saving) return;
    const occ = occurrenceStartAt || eventToEdit.startAt;
    saving = true;
    try {
      await deleteEvent(eventToEdit, { scope: 'occurrence', occurrenceStartAt: occ });
      showDeleteConfirm = false;
      prefilledForEventId = null;
      onCreated();
      onClose();
    } catch (e) {
      eventError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }


  // Keep ToDo due date in sync with the selected event date until the user edits it.
  $: if (open && todoDueAutofill) {
    todoDueDateStr = startDateStr || yyyymmddLocal(selectedDate);
  }
</script>

{#if open && showDeleteConfirm && eventToEdit}
  <DeleteEventSheet error={eventError} title={eventToEdit.title} {saving} onCancel={() => showDeleteConfirm = false}
    onDelete={deleteSeries} onOccurrence={eventToEdit.recurrence?.freq ? deleteOccurrence : undefined} />
{:else if open}
  <SideSheet title={eventToEdit ? 'Termin bearbeiten' : 'Neuen Termin erstellen'} subtitle={eventToEdit || minimal ? '' : 'Plane deine Zeit. Ganz einfach.'} {minimal} {onClose} {tone} formId="dashbo-event-edit"
    primaryLabel={saving ? 'Speichern…' : eventToEdit ? 'Speichern' : 'Termin erstellen'} disabled={!title.trim() || !calendarReady} busy={saving || todoSaving}>
    <svelte:fragment slot="headerActions">
      {#if eventToEdit}<button type="button" class="sheet-icon-button" aria-label="Termin löschen" title="Termin löschen" on:click={() => { eventError = ''; showDeleteConfirm = true; }}><SheetIcon name="trash" size={17} /></button>{/if}
    </svelte:fragment>
    {#if eventToEdit?.recurrence?.freq}<p class="mb-4 text-sm text-emerald-200">{editScope === 'occurrence' ? 'Nur dieser Termin wird bearbeitet.' : 'Änderungen gelten für die ganze Serie.'}</p>{/if}
    <form class="sheet-form" id="dashbo-event-edit" on:submit|preventDefault={submit}>
      {#if eventError}<p class="text-sm text-red-200" role="alert">{eventError}</p>{/if}
      <EventSheetFields {minimal} bind:title bind:startDate={startDateStr} bind:endDate={endDateStr} bind:startTime bind:endTime bind:allDay bind:location bind:recurrence showRepeat={!(eventToEdit && editScope === 'occurrence')} showEndDate={timedMultiDay} bind:description />
      <EventCalendarField event={eventToEdit} prefillCalendarId={prefill?.webCalendarId ?? null} bind:webCalendarId bind:ready={calendarReady} bind:tags bind:persons disabled={saving}
        onTargetChange={() => { tagId = null; personIds = []; }} />
        <!-- Person Chips -->
        {#if persons.length > 0}
          <div class="sm:col-span-2">
            <div class="text-xs text-white/50 mb-2">Personen (optional)</div>
            <div class="flex flex-wrap gap-2">
              {#each persons as p (p.id)}
                {@const selected = personIds.includes(p.id)}
                {@const c = p.color as string}
                <button
                  type="button"
                  class={`px-3 py-1.5 rounded-control text-sm font-medium border transition active:scale-95 inline-flex items-center gap-2 ${
                    isHexColor(c)
                      ? (selected ? 'bg-white/5' : 'bg-white/5 hover:bg-white/10')
                      : selected
                        ? (personSelected[c as TagColorKey] ?? 'bg-white/15 border-white/20 text-white')
                        : (personOutline[c as TagColorKey] ?? 'border-white/15 text-white/70')
                  }`}
                  style={personChipStyle(c, selected)}
                  aria-pressed={selected}
                  on:click={() => togglePerson(p.id)}
                >
                  <span
                    class={`w-2.5 h-2.5 rounded-full ${
                      isHexColor(c) ? '' : tagBg[c as TagColorKey] ?? 'bg-white/40'
                    }`}
                    style={isHexColor(c) ? `background-color: ${c}` : ''}
                    aria-hidden="true"
                  ></span>
                  {p.name}
                </button>
              {/each}
            </div>
          </div>
        {/if}

        <!-- Tag Selection (optional) -->
        {#if tags.length > 0}
          <div class="sm:col-span-2">
            <div class="text-xs text-white/50 mb-2">Tag (optional)</div>
            <div class="flex flex-wrap gap-2">
              {#each tags as t (t.id)}
                {@const selected = tagId === t.id}
                <button
                  type="button"
                  class={`px-3 py-1.5 rounded-control text-sm font-medium border transition active:scale-95 flex items-center gap-1.5 ${
                    selected
                      ? 'bg-white/20 border-white/40 text-white'
                      : 'bg-white/5 border-white/10 text-white/60 hover:bg-white/10'
                  }`}
                  aria-pressed={selected} on:click={() => tagId = selected ? null : t.id}
                >
                  <span
                    class={`w-2.5 h-2.5 rounded-full ${
                      isHexColor(t.color) ? '' : tagBg[t.color as TagColorKey] ?? 'bg-white/40'
                    }`}
                    style={isHexColor(t.color) ? `background-color: ${t.color}` : ''}
                  ></span>
                  {t.name}
                </button>
              {/each}
            </div>
          </div>
        {/if}

        <!-- ToDos (optional) -->
        {#if todoEnabled}
          <div>
            <EventTodoToggle bind:open={todoSectionOpen} />
            {#if todoSectionOpen}

            <div class="grid gap-3">
              <div>
                {#if todoAccounts.length > 1}
                  <div class="mb-3">
                    <div class="text-[11px] uppercase tracking-widest text-white/45 mb-1">Konto</div>
                    <div class="relative">
                      <button
                        type="button"
                        class="w-full h-10 px-3 rounded-lg bg-white/10 border border-white/10 text-sm text-white/90 flex items-center gap-2 focus:outline-none focus:ring-2 focus:ring-white/10"
                        on:click={() => (todoAccountMenuOpen = !todoAccountMenuOpen)}
                      >
                        <span
                          class={`h-2.5 w-2.5 rounded-full flex-shrink-0 ${connectionColorClass(selectedTodoConnection?.color)}`}
                        ></span>
                        <span class="flex-1 text-left min-w-0">
                          <span class="block truncate">{selectedTodoConnection ? connectionLabel(selectedTodoConnection) : 'Konto wählen'}</span>
                          {#if selectedTodoConnection?.email}
                            <span class="block truncate text-xs text-white/50">{selectedTodoConnection.email}</span>
                          {/if}
                        </span>
                        <svg
                          class={`h-4 w-4 text-white/50 transition-transform ${todoAccountMenuOpen ? 'rotate-180' : ''}`}
                          viewBox="0 0 20 20"
                          fill="currentColor"
                        >
                          <path
                            fill-rule="evenodd"
                            d="M5.23 7.21a.75.75 0 011.06.02L10 10.94l3.71-3.71a.75.75 0 111.06 1.06l-4.24 4.24a.75.75 0 01-1.06 0L5.21 8.29a.75.75 0 01.02-1.08z"
                            clip-rule="evenodd"
                          />
                        </svg>
                      </button>

                      {#if todoAccountMenuOpen}
                        <div class="absolute z-10 mt-1 w-full rounded-lg bg-neutral-800 border border-white/10 shadow-lg overflow-hidden">
                          {#each todoAccounts as c (c.id)}
                            <button
                              type="button"
                              class={`w-full px-3 py-2 flex items-center gap-2 text-sm text-white/90 hover:bg-white/10 transition-colors ${c.id === todoSelectedConnectionId ? 'bg-white/5' : ''}`}
                              on:click={() => {
                                todoSelectedConnectionId = c.id;
                                todoAccountMenuOpen = false;
                              }}
                            >
                              <span class={`h-2.5 w-2.5 rounded-full flex-shrink-0 ${connectionColorClass(c.color)}`}></span>
                              <span class="flex-1 text-left min-w-0">
                                <span class="block truncate">{connectionLabel(c)}</span>
                                {#if c.email}
                                  <span class="block truncate text-xs text-white/50">{c.email}</span>
                                {/if}
                              </span>
                            </button>
                          {/each}
                        </div>
                      {/if}
                    </div>
                  </div>
                {/if}

                {#if todoSelectedConnectionId !== SUPER_PRODUCTIVITY_ID && todoListNames.length > 1}
                  <div class="mb-3">
                    <div class="text-[11px] uppercase tracking-widest text-white/45 mb-1">Liste</div>
                    <div class="relative">
                      <select
                        class="w-full h-10 px-3 pr-10 rounded-lg bg-white/10 border border-white/10 text-sm text-white/90 appearance-none focus:outline-none focus:ring-2 focus:ring-white/10"
                        bind:value={todoSelectedListName}
                      >
                        {#each todoListNames as ln}
                          <option class="bg-neutral-900 text-white" value={ln}>{ln}</option>
                        {/each}
                      </select>
                      <svg
                        class="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 h-4 w-4 text-white/50"
                        viewBox="0 0 20 20"
                        fill="currentColor"
                      >
                        <path
                          fill-rule="evenodd"
                          d="M5.23 7.21a.75.75 0 011.06.02L10 10.94l3.71-3.71a.75.75 0 111.06 1.06l-4.24 4.24a.75.75 0 01-1.06 0L5.21 8.29a.75.75 0 01.02-1.08z"
                          clip-rule="evenodd"
                        />
                      </svg>
                    </div>
                  </div>
                {/if}
              </div>

              <div>
                <div class="text-[11px] uppercase tracking-widest text-white/45 mb-1">Was muss gemacht werden?</div>
                <textarea
                  class="w-full min-h-[96px] px-3 py-2 rounded-control bg-white/5 border border-white/10 text-sm placeholder:text-white/40 focus:outline-none focus:ring-2 focus:ring-white/30"
                  placeholder="Eine Zeile = ein ToDo\nz.B. Müll rausbringen\nEinkaufsliste schreiben"
                  bind:value={todoText}
                ></textarea>
                <div class="mt-1 flex items-center justify-between">
                  <div class="flex items-center gap-2 min-w-0">
                    <div class="text-xs text-white/40 whitespace-nowrap">{todoSelectedConnectionId === SUPER_PRODUCTIVITY_ID ? 'Geplant für' : 'Fällig (optional)'}</div>
                    <div class="flex items-center gap-1">
                      <input
                        type="date"
                        class="h-8 px-2 rounded-lg bg-white/10 border border-white/10 text-xs text-white/90 focus:outline-none focus:ring-2 focus:ring-white/10"
                        bind:value={todoDueDateStr}
                        on:input={() => (todoDueAutofill = false)}
                      />
                      {#if todoDueDateStr}
                        <button
                          type="button"
                          class="h-8 w-8 rounded-lg bg-white/10 hover:bg-white/15 active:scale-95 transition grid place-items-center text-white/70"
                          aria-label="Fälligkeit löschen"
                          on:click={() => {
                            todoDueDateStr = '';
                            todoDueAutofill = false;
                          }}
                        >
                          ✕
                        </button>
                      {/if}
                    </div>
                  </div>
                  <div class="text-xs text-white/50 whitespace-nowrap">{parseTodos(todoText).length} ToDo(s)</div>
                </div>

                {#if todoError}
                  <div class="mt-2 text-xs text-rose-300">{todoError}</div>
                {/if}
              </div>
            </div>
          {/if}
          </div>
        {/if}
    </form>
  </SideSheet>
{/if}
