<script lang="ts">
  import { settingsDraft } from '$lib/settingsDraft';
  import { pushToast } from '$lib/stores/toast';
  import SheetIcon from '../SheetIcon.svelte';
  import SideSheet from '../SideSheet.svelte';
  export let onSaved: () => Promise<void>;
  const draft = settingsDraft();
  const status = draft.state;

  async function saveAndLeave() {
    if (await draft.save()) draft.resolveLeave(true);
  }

  async function save() {
    if (await draft.save()) {
      pushToast('Einstellungen gespeichert', 'success');
      try { await onSaved(); }
      catch { pushToast('Gespeichert. Aktuelle Einstellungen konnten nicht neu geladen werden.', 'error'); }
    }
  }
</script>

{#if $status.count || $status.saving}
  <div class="save-dock" aria-label="Ungespeicherte Einstellungen" role="region">
    {#if $status.errors.length}
      <div role="alert" class="save-errors">
        {#each $status.errors as message}<p>{message}</p>{/each}
      </div>
    {/if}
    <button class="dashbo-primary" type="button" disabled={$status.saving} on:click={save}>
      <SheetIcon name="check" size={18}/>{$status.saving ? 'Speichert …' : 'Änderungen speichern'}
      <span class="count" aria-label={`${$status.count} geänderte Bereiche`}>{$status.count}</span>
    </button>
  </div>
{/if}
{#if $status.confirmLeave}
  <SideSheet title="Ungespeicherte Änderungen" icon="note" primaryLabel="Änderungen speichern" cancelLabel="Verwerfen"
    busy={$status.saving} onClose={() => draft.resolveLeave(false)} onPrimary={saveAndLeave} onSecondary={() => draft.resolveLeave(true)}>
    <p>Möchtest du deine Änderungen vor dem Verlassen der Einstellungen speichern?</p>
    {#if $status.errors.length}
      <div role="alert" class="save-errors">
        {#each $status.errors as message}<p>{message}</p>{/each}
      </div>
    {/if}
  </SideSheet>
{/if}

<style>
  .save-dock { position:fixed; z-index:70; left:max(16px,env(safe-area-inset-left)); bottom:max(18px,env(safe-area-inset-bottom)); max-width:min(410px,calc(100vw - 32px)); }
  :global(html[data-dashbo-typing="page"]) .save-dock { bottom:calc(max(18px,env(safe-area-inset-bottom)) + var(--touch-keyboard-height,0px)); }
  button { display:flex; align-items:center; gap:9px; min-height:46px; padding:9px 16px; border-radius:15px; font-size:14px; font-weight:650; box-shadow:0 6px 26px #0007; }
  button:disabled { opacity:.74; }
  .count { min-width:21px; padding:1px 5px; border:1px solid currentColor; border-radius:20px; font-size:11px; }
  .save-errors { margin-bottom:8px; padding:10px 12px; border:1px solid #f5979750; border-radius:12px; color:#ffd2cd; background:#392426; font-size:13px; overflow-wrap:anywhere; }
</style>
