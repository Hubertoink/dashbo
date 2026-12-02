<script lang="ts">
  import ExpandIcon from "./ExpandIcon.svelte";
  import { onMount } from 'svelte';
  import { fetchTodos, updateTodo, type TodoItemDto } from '$lib/api';
  import { isDesktop } from '$lib/desktop';
  import { preferredTaskSource, taskProviderWarning, taskSources } from '$lib/taskSources';
  import TodoModal from '$lib/components/TodoModal.svelte';

  export let variant: 'panel' | 'plain' = 'panel';
  export let expanded = false;
  export let detailed: boolean | undefined = undefined;
  $: showDetails = detailed ?? expanded;
  export let compact = false;
  export let onToggleExpand: (() => void) | null = null;
  export let showAddButton = true;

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

  async function load(showLoading = true) {
    if (showLoading) loading = true;
    error = null;
    try {
      const r = await fetchTodos();
      listName = r.listName;
      listNames = Array.isArray(r.listNames) ? r.listNames : [];
      items = r.items;
      error = taskProviderWarning(r) || null;
      const sources = await taskSources(r);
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
      error = e?.message || 'Fehler beim Laden';
    } finally {
      loading = false;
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

<div class="{containerClass} {showDetails ? 'flex-1 flex flex-col min-h-0' : ''}">
  <div class="mb-2 flex items-center justify-between">
    <div class="text-base font-semibold">To Do</div>
    <div class="flex items-center gap-1">
      {#if onToggleExpand}
        <button
          type="button"
          class="p-1 rounded text-white/60 hover:text-white hover:bg-white/10 transition-colors"
          on:click|stopPropagation={onToggleExpand}
          aria-expanded={expanded} aria-label={expanded ? 'Aufgaben verkleinern' : 'Aufgaben vergrößern'}
          title={expanded ? 'Verkleinern' : 'Vergrößern'}
        >
          <ExpandIcon {expanded} />
        </button>
      {/if}

      {#if showAddButton}
        <button
          type="button"
          class="p-1 rounded text-white/60 hover:text-white hover:bg-white/10 transition-colors"
          on:click|stopPropagation={openCreate}
          title="ToDo hinzufügen"
          aria-label="ToDo hinzufügen"
        >
          <svg class="w-4 h-4" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" d="M12 4v16m8-8H4" />
          </svg>
        </button>
      {/if}
    </div>
  </div>
    <div data-widget-scroll class="space-y-2 {showDetails ? 'flex-1 overflow-y-auto hover-scroll' : ''}">
      {#if error}<p role="status" class="text-sm text-amber-200">{error}</p>{/if}
      {#if visibleItems.length === 0}
        <div class="text-white/50 text-sm">Keine ToDos</div>
      {:else}
        {#each showDetails ? visibleItems : visibleItems.slice(0, compact ? 3 : 5) as item (`${item.connectionId}:${item.listId}:${item.taskId}`)}
          {@const key = `${item.connectionId}:${item.listId}:${item.taskId}`}
          {@const dueLabel = formatDue(item.dueAt)}
          <div class="flex items-center gap-2">
            <button
              class="h-6 w-6 rounded border border-white/30 flex items-center justify-center"
              on:click={() => toggleCompleted(item)}
              disabled={saving.has(key)}
              aria-label="Toggle completed"
            >
              {#if item.completed}
                <span class="text-sm">✓</span>
              {/if}
            </button>

            <div
              class={`h-2.5 w-2.5 rounded-full ${connectionColorClass(item.color)}`}
              title={item.connectionLabel}
            ></div>

            <button
              class={`flex-1 text-left text-base truncate ${item.completed ? 'line-through opacity-60' : ''}`}
              on:click={() => openEdit(item)}
              title={item.title}
            >
              {item.title}{dueLabel ? ` (${dueLabel})` : ''}
            </button>
          </div>
        {/each}
      {/if}
    </div>
</div>

<TodoModal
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
