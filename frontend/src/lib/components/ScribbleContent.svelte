<script lang="ts">
  import type { ScribbleDto } from '$lib/api';

  export let note: ScribbleDto;
  export let size: string;
  export let full = false;
</script>

{#if note.text}
  <span class="{size} block overflow-hidden bg-white p-3 text-left text-zinc-900">
    <span class="whitespace-pre-wrap [overflow-wrap:anywhere]" class:line-clamp-4={!full}>{note.text}</span>
  </span>
{:else}
  <img src={note.imageData} alt="Handschriftliche Notiz" class="{size} object-contain" />
{/if}
