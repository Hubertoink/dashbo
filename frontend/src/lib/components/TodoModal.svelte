<script lang="ts">
  import SideSheet from "./SideSheet.svelte";
  import { createTodo, updateTodo, type TodoItemDto } from '$lib/api';
  import { pushToast } from '$lib/stores/toast';
  import { draftNotice, SUPER_PRODUCTIVITY_ID } from '$lib/taskSources';

  export let open: boolean;
  export let minimal = false;
  export let tone: 'light' | 'dark' = 'light';
  export let onClose: () => void;
  export let onSaved: () => void;

  export let mode: 'create' | 'edit' = 'create';
  export let item: TodoItemDto | null = null;

  export let listNames: string[] = [];
  export let selectedListName: string = '';
  export let onChangeListName: (value: string) => void = () => {};

  export let connections: Array<{ id: number; label: string; color?: string }> = [];
  export let selectedConnectionId: number | null = null;
  export let onChangeConnectionId: (value: number | null) => void = () => {};

  // Optional prefill for create mode
  export let prefillDueAt: string | null = null;

  let title = '';
  let description = '';
  let dateStr = '';
  let dueDateStr = '';
  let saving = false;
  let error: string | null = null;

  let prevOpen = false;
  let prefilledKey: string | null = null;

  function yyyymmddLocalFromIso(iso: string | null | undefined): string {
    if (!iso) return '';
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return '';
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
  }

  function toIsoStartOfDay(date: string): string | null {
    if (!date) return null;
    const [y, mo, da] = date.split('-').map((x) => Number(x));
    if (!y || !mo || !da) return null;
    const d = new Date();
    d.setFullYear(y, mo - 1, da);
    // Use local noon to avoid timezone offsets pushing the ISO date to the previous/next day.
    d.setHours(12, 0, 0, 0);
    return d.toISOString();
  }

  $: if (!open) {
    saving = false;
    error = null;
    prevOpen = false;
    prefilledKey = null;
  }

  $: if (open && !prevOpen) {
    error = null;

    if (mode === 'edit' && item) {
      const key = `${item.connectionId}:${item.listId}:${item.taskId}`;
      if (prefilledKey !== key) {
        prefilledKey = key;
        title = item.title ?? '';
        description = item.bodyPreview ?? '';
        dateStr = yyyymmddLocalFromIso(item.startAt ?? null);
        dueDateStr = yyyymmddLocalFromIso(item.dueAt);
      }
    } else {
      title = '';
      description = '';
      const shared = selectedConnectionId === SUPER_PRODUCTIVITY_ID;
      dateStr = shared ? yyyymmddLocalFromIso(prefillDueAt) : yyyymmddLocalFromIso(new Date().toISOString());
      dueDateStr = shared ? '' : yyyymmddLocalFromIso(prefillDueAt);
    }

    prevOpen = true;
  }

  async function submit() {
    if (saving) return;
    if (!title.trim()) {
      error = 'Bitte einen Namen eingeben.';
      return;
    }

    saving = true;
    error = null;

    const startAt = dateStr ? toIsoStartOfDay(dateStr) : null;
    const dueAt = dueDateStr ? toIsoStartOfDay(dueDateStr) : null;
    const desc = description.trim() ? description.trim() : null;

    try {
      if (mode === 'edit' && item) {
        await updateTodo({
          connectionId: item.connectionId,
          listId: item.listId,
          taskId: item.taskId,
          ...(title.trim() !== item.title ? { title: title.trim() } : {}),
          ...(desc !== (item.bodyPreview || null) ? { description: desc } : {}),
          ...(dateStr !== yyyymmddLocalFromIso(item.startAt) ? { startAt } : {}),
          ...(dueDateStr !== yyyymmddLocalFromIso(item.dueAt) ? { dueAt } : {}),
        });
        pushToast('ToDo gespeichert', 'success');
      } else {
        const result = await createTodo({
          ...(selectedConnectionId != null ? { connectionId: selectedConnectionId } : {}),
          ...(selectedListName && selectedListName.trim() ? { listName: selectedListName.trim() } : {}),
          title: title.trim(),
          description: desc,
          startAt,
          ...(dueAt ? { dueAt } : {}),
        });
        const notice = draftNotice(result);
        pushToast(notice || 'ToDo erstellt', notice ? 'info' : 'success', notice ? 7000 : 2200);
      }

      onSaved();
      onClose();
    } catch (e: any) {
      error = e?.message || 'Fehler beim Speichern';
    } finally {
      saving = false;
    }
  }
</script>

{#if open}
  <SideSheet title={mode === 'edit' ? 'Aufgabe bearbeiten' : 'Neue Aufgabe'} icon="task" fitContent {minimal} {tone} {onClose}
    formId="dashbo-task-form" primaryLabel={saving ? 'Speichern…' : mode === 'edit' ? 'Speichern' : 'Aufgabe erstellen'} busy={saving} disabled={!title.trim()}>
    <form id="dashbo-task-form" class="sheet-form" on:submit|preventDefault={submit}>
      <label><span class="sheet-label">Titel</span><input class="sheet-field" data-kb-context="task" data-sheet-focus required bind:value={title} placeholder="Was ist zu erledigen?" /></label>
      {#if mode === 'create' && connections.length > 1}
        <label><span class="sheet-label">Konto</span>
          <select class="sheet-field" value={selectedConnectionId} on:change={e => onChangeConnectionId(Number(e.currentTarget.value))}>
            {#each connections as account}<option value={account.id}>{account.label}</option>{/each}
          </select>
        </label>
      {/if}
      {#if mode === 'create' && selectedConnectionId !== SUPER_PRODUCTIVITY_ID && listNames.length > 1}
        <label><span class="sheet-label">Liste</span><select class="sheet-field" value={selectedListName} on:change={e => onChangeListName(e.currentTarget.value)}>
          {#each listNames as list}<option value={list}>{list}</option>{/each}
        </select></label>
      {/if}
      <div class="grid grid-cols-2 gap-3">
        <label><span class="sheet-label">Geplant für</span><input class="sheet-field" type="date" bind:value={dateStr}/></label>
        <label><span class="sheet-label">Fällig am</span><input class="sheet-field" type="date" bind:value={dueDateStr}/></label>
      </div>
      <label><span class="sheet-label">Beschreibung</span><textarea rows="4" class="sheet-field" placeholder="Notizen zur Aufgabe" data-kb-context="note" bind:value={description}></textarea></label>
      {#if error}<p role="alert" class="text-sm text-rose-300">{error}</p>{/if}
    </form>
  </SideSheet>
{/if}
