<script lang="ts">
  import SheetIcon from './SheetIcon.svelte';
  export let open: boolean;
</script>
<button type="button" aria-expanded={open} on:click={() => open = !open}>
  <SheetIcon name={open ? 'minus' : 'plus'} size={15}/>{open ? 'ToDos ausblenden' : 'ToDo(s) hinzufügen'}
</button>
<style>
  button { display: inline-flex; align-items: center; justify-content: center; gap: 6px; min-height: 36px; padding: 5px 13px; border: 1px solid #ffffff29; border-radius: var(--dialog-control-radius); background: #ffffff0a; color: #f0f3ee; font-size: 13px; }
  button:hover { background: #ffffff18; }
</style>
