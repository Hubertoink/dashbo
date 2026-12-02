<script context="module" lang="ts">
  export type RecurringEditScope = 'series' | 'occurrence';
</script>

<script lang="ts">
  import SideSheet from "./SideSheet.svelte";

  export let open = false;
  export let tone: 'light' | 'dark' = 'light';
  export let title: string = '';
  export let onChoose: (scope: RecurringEditScope) => void;
  export let onClose: () => void;

</script>

{#if open}
  <SideSheet title="Serientermin bearbeiten" icon="repeat" {tone} {onClose}>
    <p class="mb-4 text-sm text-white/70">Für welche Termine von „{title}“ sollen die Änderungen gelten?</p>
    <div class="grid gap-3">
      <button type="button" class="rounded-control border border-white/15 bg-white/5 px-4 py-3 text-left" on:click={() => onChoose('occurrence')}>Nur dieser Termin</button>
      <button type="button" class="rounded-control border border-white/15 bg-white/5 px-4 py-3 text-left" on:click={() => onChoose('series')}>Ganze Serie</button>
    </div>
  </SideSheet>
{/if}
