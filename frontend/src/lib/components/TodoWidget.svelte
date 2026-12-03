<script lang="ts">
  import Maximize2 from '@lucide/svelte/icons/maximize-2';
  import Minimize2 from '@lucide/svelte/icons/minimize-2';
  import { onMount } from 'svelte';
  import { fetchTodos, updateTodo, type TodoItemDto } from '$lib/api';
  import { isDesktop } from '$lib/desktop';
  import { preferredTaskSource, taskProviderWarning, taskSources } from '$lib/taskSources';
  import TodoModal from '$lib/components/TodoModal.svelte';
  import ClipboardCheck from '@lucide/svelte/icons/clipboard-check';
  import Plus from '@lucide/svelte/icons/plus';
  import Check from '@lucide/svelte/icons/check';
  import EllipsisVertical from '@lucide/svelte/icons/ellipsis-vertical';

  export let variant: 'panel' | 'plain' = 'panel';
  export let expanded = false;
  export let detailed: boolean | undefined = undefined;
  $: showDetails = detailed ?? expanded;
  export let compact = false;
  export let onToggleExpand: (() => void) | null = null;
  export let showAddButton = true;
  export let minimal = false;

  let listName = 'Dashbo';
  let listNames: string[] = [];
  let items: TodoItemDto[] = [];
  let loading = true;
  let error: string | null = null;

  let saving = new Set<string>();

  let modalOpen = false;
  let modalMode: 'create' | 'edit' = 'create';
  let modalItem: TodoItemDto | null = null;
  let modalListName = '';
  let modalConnectionId: number | null = null;

  const DASHBO_TODO_CONNECTION_ID = -1;
  const DASHBO_TODO_CONNECTION = { id: DASHBO_TODO_CONNECTION_ID, label: 'Dashbo', color: 'emerald' } as const;
  let availableConnections: Array<{ id: number; label: string; color?: string }> = [DASHBO_TODO_CONNECTION];

  const TODOS_CACHE_KEY = 'dashbo_todos_cache_v1';
  const TODOS_CACHE_TTL_MS = 5 * 60 * 1000;

  const HIDE_COMPLETED_AFTER_MS = 2 * 24 * 60 * 60 * 1000; // 2 Tage
  let loadId = 0;

  async function load(showLoading = true) {
    const requestId = ++loadId;
    if (showLoading) loading = true;
    error = null;
    try {
      const r = await fetchTodos();
      if (requestId !== loadId) return;
      listName = r.listName;
      listNames = Array.isArray(r.listNames) ? r.listNames : [];
      items = r.items;
      error = taskProviderWarning(r) || null;
      const sources = await taskSources(r);
      if (requestId !== loadId) return;
      availableConnections = [DASHBO_TODO_CONNECTION, ...sources.map(c => ({
        id: c.id, label: c.displayName || c.email || `Outlook ${c.id}`, color: c.color, preferred: c.preferred
      }))];

      if (!isDesktop() && typeof localStorage !== 'undefined') {
        try {
          localStorage.setItem(
            TODOS_CACHE_KEY,
            JSON.stringify({ at: Date.now(), listName: r.listName, items: r.items })
          );
        } catch {
          // ignore storage errors
        }
      }
    } catch (e: any) {
      if (requestId === loadId) error = e?.message || 'Fehler beim Laden';
    } finally {
      if (requestId === loadId) loading = false;
    }
  }

  async function toggleCompleted(item: TodoItemDto) {
    const key = `${item.connectionId}:${item.listId}:${item.taskId}`;
    if (saving.has(key)) return;
    saving = new Set(saving).add(key);
    // Optimistic update: toggle immediately in UI
    const newCompleted = !item.completed;
    items = items.map((i) =>
      i.taskId === item.taskId && i.listId === item.listId && i.connectionId === item.connectionId
        ? { ...i, completed: newCompleted, status: newCompleted ? 'completed' : 'notStarted' }
        : i
    );
    // Re-sort after optimistic update
    items = items.sort((a, b) => {
      if (a.completed !== b.completed) return a.completed ? 1 : -1;
      const ad = a.dueAt ? new Date(a.dueAt).getTime() : Number.POSITIVE_INFINITY;
      const bd = b.dueAt ? new Date(b.dueAt).getTime() : Number.POSITIVE_INFINITY;
      if (ad !== bd) return ad - bd;
      return a.title.localeCompare(b.title);
    });
    try {
      await updateTodo({
        connectionId: item.connectionId,
        listId: item.listId,
        taskId: item.taskId,
        completed: newCompleted,
      });
      // Background refresh without loading indicator
      await load(false);
    } catch (e: any) {
      // Revert on error
      await load(false);
      error = e?.message || 'Fehler beim Speichern';
    } finally {
      saving = new Set([...saving].filter((value) => value !== key));
    }
  }

  function openCreate() {
    modalMode = 'create';
    modalItem = null;
    modalListName = (listNames && listNames.length > 0 ? listNames[0] : listName) || '';
    modalConnectionId = preferredTaskSource(modalConnections, modalConnections[0]?.id ?? DASHBO_TODO_CONNECTION_ID);
    modalOpen = true;
  }

  function openEdit(item: TodoItemDto) {
    modalMode = 'edit';
    modalItem = item;
    modalListName = '';
    modalConnectionId = null;
    modalOpen = true;
  }

  function closeModal() {
    modalOpen = false;
  }

  $: modalConnections = Array.from(
    new Map(
      [...items.map((i) => ({ id: i.connectionId, label: i.connectionLabel || 'Outlook', color: i.color })), ...availableConnections]
        .map((c) => [String(c.id), c])
    ).values()
  ).sort((a, b) => a.label.localeCompare(b.label));

  $: visibleItems = items.filter((item) => {
    if (!item.completed) return true;
    if (!item.completedAt) return true;
    const completedTs = new Date(item.completedAt).getTime();
    if (Number.isNaN(completedTs)) return true;
    const nowTs = Date.now();
    return nowTs - completedTs <= HIDE_COMPLETED_AFTER_MS;
  });

  $: multipleSources = new Set(visibleItems.map((item) => item.connectionId)).size > 1;

  $: containerClass =
    variant === 'plain' ? 'text-white' : 'rounded-lg bg-white/5 p-3 text-white';

  function formatDue(dueAt: string | null) {
    if (!dueAt) return '';
    const d = new Date(dueAt);
    if (Number.isNaN(d.getTime())) return '';
    return d.toLocaleDateString('de-DE', { day: '2-digit', month: '2-digit' });
  }

  function colorClass(name: string) {
    const n = String(name || '').toLowerCase();
    switch (n) {
      case 'red':
        return 'bg-red-500';
      case 'orange':
        return 'bg-orange-500';
      case 'amber':
        return 'bg-amber-500';
      case 'yellow':
        return 'bg-yellow-400';
      case 'lime':
        return 'bg-lime-500';
      case 'green':
        return 'bg-green-500';
      case 'emerald':
        return 'bg-emerald-500';
      case 'teal':
        return 'bg-teal-500';
      case 'cyan':
        return 'bg-cyan-500';
      case 'sky':
        return 'bg-sky-500';
      case 'blue':
        return 'bg-blue-500';
      case 'indigo':
        return 'bg-indigo-500';
      case 'violet':
        return 'bg-violet-500';
      case 'purple':
        return 'bg-purple-500';
      case 'fuchsia':
        return 'bg-fuchsia-500';
      case 'pink':
        return 'bg-pink-500';
      case 'rose':
        return 'bg-rose-500';
      case 'slate':
        return 'bg-slate-500';
      case 'gray':
        return 'bg-gray-500';
      case 'zinc':
        return 'bg-zinc-500';
      case 'neutral':
        return 'bg-neutral-500';
      case 'stone':
        return 'bg-stone-500';
      default:
        return 'bg-cyan-500';
    }
  }

  function connectionColorClass(name: string) {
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
        return colorClass(name);
    }
  }

  onMount(() => {
    // Try cache first so the widget appears instantly when switching screens.
    if (!isDesktop() && typeof localStorage !== 'undefined') {
      try {
        const raw = localStorage.getItem(TODOS_CACHE_KEY);
        if (raw) {
          const parsed = JSON.parse(raw) as { at?: number; listName?: string; items?: TodoItemDto[] };
          const at = typeof parsed?.at === 'number' ? parsed.at : 0;
          const isFresh = at > 0 && Date.now() - at <= TODOS_CACHE_TTL_MS;
          if (isFresh && typeof parsed?.listName === 'string' && Array.isArray(parsed?.items)) {
            listName = parsed.listName;
            items = parsed.items;
            loading = false;
          }
        }
      } catch {
        // ignore cache errors
      }
    }

    // Always refresh in background.
    void load(false);

    const t = setInterval(() => void load(false), 60_000);
    const refresh = () => { void load(false); };
    window.addEventListener('todos-changed', refresh);
    return () => {
      clearInterval(t);
      window.removeEventListener('todos-changed', refresh);
    };
  });
</script>

<div class="todo {containerClass} {showDetails ? 'flex-1 flex flex-col min-h-0' : ''}">
  <div class="todo-head">
    {#if !minimal}<h3><ClipboardCheck size={19} aria-hidden="true" /> To Do</h3>{/if}
    <div class="todo-tools">
      {#if onToggleExpand}
        <button
          type="button"
          class="widget-icon-button"
          on:click|stopPropagation={onToggleExpand}
          aria-expanded={expanded} aria-label={expanded ? 'Aufgaben verkleinern' : 'Aufgaben vergrößern'}
          title={expanded ? 'Verkleinern' : 'Vergrößern'}
        >
          {#if expanded}<Minimize2 size={18}/>{:else}<Maximize2 size={18}/>{/if}
        </button>
      {/if}

      {#if showAddButton}
        <button
          type="button"
          class="widget-icon-button"
          on:click|stopPropagation={openCreate}
          title="ToDo hinzufügen"
          aria-label="ToDo hinzufügen"
        >
          <Plus size={18} />
        </button>
      {/if}
    </div>
  </div>
    <div data-widget-scroll class="todo-list {showDetails ? 'flex-1 overflow-y-auto hover-scroll' : ''}">
      {#if error}<p role="status" class="text-sm text-amber-200">{error}</p>{/if}
      {#if visibleItems.length === 0}
        <div class="text-white/50 text-sm py-2">Keine ToDos</div>
      {:else}
        {#each showDetails ? visibleItems : visibleItems.slice(0, compact ? 3 : 5) as item (`${item.connectionId}:${item.listId}:${item.taskId}`)}
          {@const key = `${item.connectionId}:${item.listId}:${item.taskId}`}
          {@const dueLabel = formatDue(item.dueAt)}
          <div class="todo-row">
            <button
              class="check"
              class:done={item.completed}
              on:click={() => toggleCompleted(item)}
              disabled={saving.has(key)}
              aria-label="Toggle completed"
              aria-pressed={item.completed}
            >
              <span>{#if item.completed}<Check size={14} strokeWidth={3} />{/if}</span>
            </button>

            {#if multipleSources}
              <i class={`source ${connectionColorClass(item.color)}`} title={item.connectionLabel}></i>
            {/if}

            <button
              class={`title ${item.completed ? 'line-through opacity-60' : ''}`}
              on:click={() => openEdit(item)}
              title={item.title}
            >
              {item.title}{#if dueLabel}<small> ({dueLabel})</small>{/if}
            </button>

            <button type="button" class="more" aria-label={`${item.title} bearbeiten`} title="Bearbeiten" on:click={() => openEdit(item)}>
              <EllipsisVertical size={16} />
            </button>
          </div>
        {/each}
      {/if}
    </div>
</div>

<style>
  .todo-head {display:flex;align-items:center;justify-content:space-between;gap:8px;min-height:52px;}
  .todo-head h3 {display:flex;align-items:center;gap:10px;margin:0;font-size:1rem;font-weight:600;}
  .todo-tools {display:flex;align-items:center;gap:4px;}
  .todo-list {display:flex;flex-direction:column;}
  .todo-row {display:flex;align-items:center;gap:6px;min-height:44px;}
  .todo-row + .todo-row {border-top:1px solid rgb(255 255 255 / 9%);}
  .check {display:grid;place-items:center;width:36px;height:40px;margin-left:-8px;flex:none;}
  .check span {display:grid;place-items:center;width:19px;height:19px;border-radius:5px;border:1.5px solid rgb(255 255 255 / 45%);}
  .check.done span {border-color:transparent;background:var(--dashbo-accent, #8b7fd1);}
  .source {width:8px;height:8px;border-radius:50%;flex:none;}
  .title {flex:1;min-width:0;min-height:40px;text-align:left;font-size:.95rem;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;}
  .title small {margin-left:.3em;font-size:.85em;opacity:.6;}
  .more {display:grid;place-items:center;width:32px;height:40px;margin-right:-8px;flex:none;border-radius:8px;color:rgb(255 255 255 / 50%);}
  .more:hover {color:white;background:rgb(255 255 255 / 8%);}
</style>

<TodoModal
  {minimal}
  open={modalOpen}
  mode={modalMode}
  item={modalItem}
  listNames={listNames}
  selectedListName={modalListName}
  onChangeListName={(v) => (modalListName = v)}
  connections={modalConnections}
  selectedConnectionId={modalConnectionId}
  onChangeConnectionId={(v) => (modalConnectionId = v)}
  onClose={closeModal}
  onSaved={() => void load(false)}
/>
