<script lang="ts">
  const paths = {
    field: 'M2 12c4 0 3-7 7-7s3 14 7 14 3-7 6-7M2 16c4 0 5-6 8-6s3 5 6 5 3-7 6-7',
    calendar: 'M6 4h12a2 2 0 0 1 2 2v13a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2ZM8 2v4m8-4v4M4 10h16',
    task: 'M9 4H6a2 2 0 0 0-2 2v14h16V6a2 2 0 0 0-2-2h-3M9 3h6v4H9zM8 13l3 3 5-6',
    note: 'M5 3h14v12l-6 6H5zM13 21v-6h6M8 8h8m-8 3h5',
    trash: 'M3 6h18M8 6V3h8v3M5 6l1 15h12l1-15M10 10v7m4-7v7',
    close: 'm6 6 12 12M18 6 6 18',
    repeat: 'm16 2 4 4-4 4M4 11V9a3 3 0 0 1 3-3h13M8 22l-4-4 4-4m12-1v2a3 3 0 0 1-3 3H4',
    search: 'M20.5 20.5 16 16M18 10.5A7.5 7.5 0 1 1 3 10.5a7.5 7.5 0 0 1 15 0Z',
    list: 'M8 6h12M8 12h12M8 18h8M4 6h.01M4 12h.01M4 18h.01',
    clock: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0ZM12 6v6l4 2',
    description: 'M5 4h14v16H5zM8 8h8m-8 4h8m-8 4h4',
    plus: 'M12 5v14M5 12h14',
    minus: 'M5 12h14',
    location: 'M19 10c0 5-7 11-7 11s-7-6-7-11a7 7 0 1 1 14 0ZM15 10a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z',
    check: 'm5 12 4 4L19 6',
    edit: 'm14 5 5 5M3 21l5-1L21 7l-4-4L4 16z'
  };
  export let name: keyof typeof paths;
  export let size = 20;
</script>
<svg aria-hidden="true" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"><path d={paths[name]} /></svg>
