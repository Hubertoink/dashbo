<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { get } from 'svelte/store';
  import X from '@lucide/svelte/icons/x';
  import Check from '@lucide/svelte/icons/check';
  import Pencil from '@lucide/svelte/icons/pencil';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import { manageRooms, musoPlayback, outputVolume, selectOutput, type HeosGroup, type RoomSnapshot } from '$lib/stores/muso';

  export let anchor: HTMLElement;
  export let onClose: () => void;

  let dialog: HTMLDialogElement;
  let editorHeading: HTMLElement;
  let snapshot: RoomSnapshot | null = null;
  let level: number | null = null;
  let gainRevision = 0;
  let writing = false;
  let busy = false;
  let mounted = false;
  let error = '', volumeError = '', address = '';
  let editor: { group?: HeosGroup; leader: number; members: number[] } | null = null;
  const leaderOf = (group: HeosGroup) => group.players.find(p => p.role.toLowerCase() === 'leader')?.pid ?? group.gid;
  $: output = $musoPlayback?.output ?? null;
  $: connected = !!$musoPlayback;
  $: if (mounted && connected) void readVolume(output);
  $: groups = snapshot?.groups ?? [];
  $: players = snapshot?.players ?? [];
  $: free = players.filter(p => !groups.some(g => g.players.some(m => m.pid === p.pid)));
  $: choices = editor?.group ? players.filter(p => free.includes(p) || editor?.group?.players.some(m => m.pid === p.pid)) : free;
  $: groupActive = groups.find(g => g.players.some(m => m.pid === output));
  $: outputName = output === null ? 'Dieser Computer' : groupActive?.name || players.find(p => p.pid === output)?.name || $musoPlayback?.outputName || 'Lautsprecher';

  function position() {
    const rect = anchor.getBoundingClientRect();
    const width = dialog.offsetWidth;
    const inset = 12;
    dialog.style.left = Math.max(inset, Math.min(rect.right - width, innerWidth - width - inset)) + 'px';
    const below = innerHeight - rect.bottom - inset - 8;
    const above = rect.top - inset - 8;
    const opensAbove = below < 350 && above > below;
    dialog.style.maxHeight = Math.max(160, opensAbove ? above : below) + 'px';
    dialog.style.top = opensAbove ? 'auto' : Math.max(inset, rect.bottom + 8) + 'px';
    dialog.style.bottom = opensAbove ? innerHeight - rect.top + 8 + 'px' : 'auto';
  }

  onMount(() => {
    dialog.showModal();
    position();
    mounted = true;
    void readRooms();
    window.addEventListener('resize', position);
    return () => { mounted = false; gainRevision++; window.removeEventListener('resize', position); };
  });

  async function readVolume(id: number | null) {
    const revision = ++gainRevision;
    level = null;
    volumeError = '';
    try {
      const confirmed = await outputVolume(id);
      if (revision === gainRevision) level = confirmed;
    } catch (e) {
      if (revision === gainRevision) volumeError = String(e);
    }
  }

  async function commitVolume(value: number) {
    if (busy || writing || level == null) return;
    writing = true;
    const revision = ++gainRevision;
    level = value;
    volumeError = '';
    try {
      const confirmed = await outputVolume(output, value);
      if (revision === gainRevision) level = confirmed;
    } catch (e) {
      if (revision === gainRevision) {
        await readVolume(output);
        volumeError = String(e);
      }
    } finally { writing = false; }
  }

  async function readRooms(ip?: string) {
    if (busy || writing) return;
    busy = true;
    error = '';
    try {
      snapshot = await manageRooms({ kind: 'refresh', address: ip });
      if (mounted) await readVolume(get(musoPlayback)?.output ?? null);
    } catch (e) { error = String(e); snapshot = null; }
    finally { busy = false; }
  }

  async function change(work: () => Promise<unknown>) {
    if (busy || writing) return;
    busy = true;
    error = '';
    try { await work(); editor = null; }
    catch (e) {
      error = String(e);
      // A group change can succeed before the new output confirms playback.
      try { snapshot = await manageRooms({kind:'refresh'}); } catch { snapshot = null; }
      editor = null;
    } finally {
      if (mounted) await readVolume(get(musoPlayback)?.output ?? null);
      busy = false;
    }
  }

  async function edit(group?: HeosGroup) {
    const leader = group ? leaderOf(group) : (free.find(p => p.pid === output) ?? free[0])?.pid;
    if (leader === undefined) return;
    editor = {group, leader, members:group?.players.map(p => p.pid) ?? []};
    error = '';
    await tick();
    editorHeading?.focus();
  }

  function saveGroup(dissolve: boolean) {
    if (!editor) return;
    const {leader, members, group} = editor;
    void change(async () => {
      snapshot = await manageRooms({kind:'group', members:dissolve ? [leader] : [leader, ...members.filter(id => id !== leader)], previous:group?.players.map(p => p.pid) ?? []});
    });
  }

  function backdrop(event: MouseEvent) {
    if (event.target !== dialog) return;
    const box = dialog.getBoundingClientRect();
    if (event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom) dialog.close();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} class="dashbo-dialog-glass" data-muso-widget aria-labelledby="sound-title"
  on:close={onClose} on:click={backdrop}>
  <header>
    {#if editor}<button type="button" class="icon" aria-label="Zurück" disabled={busy} on:click={() => editor = null}><ChevronLeft size={17}/></button>{/if}
    <h2 id="sound-title" tabindex="-1" bind:this={editorHeading}>{editor ? (editor.group ? 'Gruppe bearbeiten' : 'Gruppe erstellen') : 'Audioausgabe'}</h2>
    <button class="icon close" type="button" aria-label="Audioausgabe schließen" on:click={() => dialog.close()}><X size={16}/></button>
  </header>
  {#if editor}
    <label class="section-label" for="room-leader">Hauptraum</label>
    <select id="room-leader" disabled={busy || !!editor.group} bind:value={editor.leader}>
      {#each choices as player}<option value={player.pid}>{player.name}</option>{/each}
    </select>
    <h3>Weitere Räume</h3>
    {#each choices.filter(p => p.pid !== editor?.leader) as player (player.pid)}
      <label class="choice"><input type="checkbox" value={player.pid} bind:group={editor.members} disabled={busy}/><span>{player.name}</span></label>
    {/each}
    <footer>
      {#if editor.group}<button class="link" disabled={busy} on:click={() => saveGroup(true)}>Gruppe auflösen</button>{/if}
      <button class="pill" disabled={busy || !editor.members.some(pid => pid !== editor?.leader)} on:click={() => saveGroup(false)}>Speichern</button>
    </footer>
  {:else}
    <div class="gain-heading"><label for="sound-gain">Lautstärke</label><output for="sound-gain">{level == null ? '–' : level + ' %'}</output></div>
    <input id="sound-gain" aria-label={'Lautstärke · ' + outputName} type="range" min="0" max="100" step="1" value={level ?? 0}
      disabled={writing || busy || level == null || !$musoPlayback} style:--fill={(level ?? 0) + '%'}
      on:input={e => level = e.currentTarget.valueAsNumber} on:change={e => commitVolume(e.currentTarget.valueAsNumber)}/>
    {#if volumeError}<p class="notice" role="status">{volumeError}</p>{/if}
    <button class="choice" aria-pressed={output === null} disabled={busy || writing || !$musoPlayback}
      on:click={() => { if (output !== null) void change(() => selectOutput(null)); }}>
      <span class="radio"></span><span>Dieser Computer<small>Lokale Audioausgabe</small></span>
    </button>
    <div class="heading"><h3>HEOS-Räume</h3><button class="icon" disabled={busy || writing} aria-label="HEOS-Räume aktualisieren" title="Aktualisieren" on:click={() => readRooms()}><RefreshCw size={14}/></button></div>
    {#each groups as group (group.gid)}
      <div class="group-row"><button class="choice" disabled={busy || writing} aria-pressed={groupActive?.gid === group.gid}
        on:click={() => { if (groupActive?.gid !== group.gid) void change(() => selectOutput(leaderOf(group))); }}><span class="radio"></span>
        <span>{group.name}<small>{group.players.map(m => players.find(p => p.pid === m.pid)?.name).filter(Boolean).join(' · ')}</small></span></button>
        <button class="icon" disabled={busy || writing} aria-label={'Gruppe bearbeiten · ' + group.name} on:click={() => edit(group)}><Pencil size={14}/></button></div>
    {/each}
    {#each free as room (room.pid)}
      <button class="choice" aria-pressed={output === room.pid} disabled={busy || writing}
        on:click={() => { if (output !== room.pid) void change(() => selectOutput(room.pid)); }}>
        <span class="radio"></span><span>{room.name}{#if room.model}<small>{room.model}</small>{/if}</span>
      </button>
    {/each}
    {#if !players.length && !error}<p class="muted" role="status">{busy ? 'Räume werden gesucht …' : 'Keine HEOS-Räume gefunden.'}</p>{/if}
    {#if free.length >= 2}<button class="pill create" disabled={busy || writing} on:click={() => edit()}>Gruppe erstellen</button>{/if}
    {#if snapshot?.presets?.length}
      <h3>Raumpresets</h3>
      {#each snapshot.presets as preset (preset.preset_id)}
        <button class="choice preset" aria-pressed={preset.state.toLowerCase() === 'active'}
          disabled={busy || writing || preset.state.toLowerCase() === 'disabled'}
          on:click={() => change(async () => { snapshot = await manageRooms({kind:'preset', id:preset.preset_id}); })}>
          <span>{preset.name}<small>{preset.state.toLowerCase() === 'disabled' ? 'Nicht verfügbar' : preset.devices.map(d => d.name).join(' · ')}</small></span>
          {#if preset.state.toLowerCase() === 'active'}<Check size={15}/>{/if}
        </button>
      {/each}
    {:else if snapshot?.presetError}<p class="muted" title={snapshot.presetError}>Raumpresets sind auf diesem HEOS-System derzeit nicht verfügbar.</p>{/if}
    <details><summary>Per IP-Adresse verbinden</summary>
      <form on:submit|preventDefault={() => readRooms(address.trim())}>
        <input bind:value={address} aria-label="IPv4-Adresse des Lautsprechers" placeholder="192.168.1.20" required/>
        <button class="pill" disabled={busy || writing || !address.trim()}>Verbinden</button>
      </form>
    </details>
  {/if}
  {#if error}<p class="notice" role="alert">{error}</p>{/if}
</dialog>

<style>
  dialog {position:fixed;inset:auto;margin:0;width:min(330px,calc(100vw - 24px));max-height:calc(100dvh - 24px);overflow:auto;
    overscroll-behavior:contain;border:1px solid var(--glass-edge);border-radius:14px;padding:14px 18px 16px;
    --glass-tint:rgb(24 27 30 / 94%);--muted:var(--glass-muted);--line:rgb(235 240 242 / 13%);font:inherit;font-size:13px;text-align:left;}
  dialog::backdrop {background:rgb(0 0 0 / 18%);}
  header,.heading,.gain-heading,.group-row,footer,form {display:flex;align-items:center;gap:8px;}
  header {margin-bottom:18px;} h2 {margin:0;font-size:17px;font-weight:550;} h2:focus {outline:0;}
  .icon {flex:none;display:grid;place-items:center;width:34px;height:34px;border-radius:50%;color:var(--muted);}
  .close,.heading .icon,.gain-heading output {margin-left:auto;}
  button:enabled:hover,summary:hover {background:rgb(255 255 255 / 7%);color:white;}
  button:focus-visible,summary:focus-visible,input:focus-visible,select:focus-visible {outline:2px solid currentColor;outline-offset:-2px;}
  button:disabled,input:disabled,select:disabled {opacity:.55;}
  .gain-heading {margin-bottom:1px;} output {font-variant-numeric:tabular-nums;color:var(--muted);}
  input[type=range] {appearance:none;width:100%;height:28px;background:transparent;cursor:pointer;margin:0 0 8px;padding:0;}
  input[type=range]::-webkit-slider-runnable-track {height:3px;border-radius:2px;background:linear-gradient(to right,#e3e5e3 var(--fill),#5a5e5e var(--fill));}
  input[type=range]::-webkit-slider-thumb {appearance:none;width:14px;height:14px;border:0;border-radius:50%;background:#eef0ee;margin-top:-5.5px;}
  .choice {display:flex;align-items:center;gap:12px;width:100%;min-height:44px;padding:9px 3px;text-align:left;border-bottom:1px solid var(--line);}
  .choice>span:not(.radio) {min-width:0;overflow-wrap:anywhere;} small {display:block;color:var(--muted);font-size:11px;margin-top:2px;}
  .radio {width:14px;height:14px;border:1px solid #939998;border-radius:50%;flex:none;display:grid;place-items:center;}
  [aria-pressed=true] .radio {border-color:currentColor;}
  [aria-pressed=true] .radio::after {content:'';width:6px;height:6px;background:currentColor;border-radius:50%;}
  .group-row {border-bottom:1px solid var(--line);} .group-row .choice {border:0;} .preset {justify-content:space-between;}
  .heading,h3,.section-label {margin-top:16px;} h3,.section-label {display:block;color:var(--muted);font-size:10px;font-weight:600;letter-spacing:.11em;text-transform:uppercase;}
  .heading h3 {margin:0;} .pill {border:1px solid var(--glass-field-edge);border-radius:99px;padding:7px 13px;font-size:12px;min-height:34px;}
  .create,footer {margin-top:12px;} footer {justify-content:flex-end;} .link {margin-right:auto;}
  details {margin-top:14px;color:var(--muted);font-size:12px;} summary {cursor:pointer;padding:5px 0;}
  form {margin-top:7px;} form input,select {border:1px solid var(--glass-field-edge);border-radius:6px;background:var(--glass-field);padding:7px 9px;min-width:0;color:inherit;}
  form input {flex:1;} select {width:100%;margin-top:6px;} input[type=checkbox] {accent-color:#d6dcda;}
  .muted,.notice {font-size:12px;margin:9px 0;color:var(--muted);} .notice {color:#ffd1b6;overflow-wrap:anywhere;}
</style>
