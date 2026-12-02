<script lang="ts">
  export let expanded = false;
</script>
<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
  stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={expanded ? 'M20 10h-6V4m0 6 7-7M4 14h6v6m0-6-7 7' : 'M14 4h6v6m0-6-7 7M10 20H4v-6m0 6 7-7'} />
</svg>
