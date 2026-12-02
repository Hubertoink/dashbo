<script lang="ts">
  import SideSheet from './SideSheet.svelte';
  export let title: string;
  export let error: string | null = null;
  export let saving = false;
  export let onCancel: () => void;
  export let onDelete: () => void;
  export let onOccurrence: (() => void) | undefined = undefined;
  let scope: 'series' | 'occurrence' = 'occurrence';
</script>
<SideSheet title="Termin löschen?" icon="trash" onClose={onCancel} primaryLabel={saving ? 'Löschen…' : 'Löschen'} busy={saving}
  onPrimary={() => onOccurrence && scope === 'occurrence' ? onOccurrence() : onDelete()} danger>
  <p class="mb-4 text-base font-medium">{title}</p>
  {#if onOccurrence}
    <fieldset class="space-y-3"><legend class="sheet-label">Welche Termine möchtest du löschen?</legend>
      <label class="flex items-center gap-3"><input type="radio" bind:group={scope} value="occurrence" />Nur diesen Termin</label>
      <label class="flex items-center gap-3"><input type="radio" bind:group={scope} value="series" />Ganze Serie</label>
    </fieldset>
  {:else}
    <p class="text-sm text-white/65">Der Termin wird aus dem Kalender entfernt.</p>
  {/if}
  {#if error}<p class="mt-4 text-sm text-rose-300" role="alert">{error}</p>{/if}
</SideSheet>
