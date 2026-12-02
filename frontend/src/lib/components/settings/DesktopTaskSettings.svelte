<script lang="ts">
  import { onMount } from 'svelte';
  import { desktopRequest } from '$lib/desktop';

  type Project = { id: string; name: string };
  type Draft = { id: number; title: string; uncertain: boolean };
  type State = {
    project: Project | null; drafts: Draft[]; canManage: boolean; profileId: number; ownProfile?: boolean;
    profiles?: { id: number; name: string | null; email: string; family: string | null }[];
  };
  let state: State = { project: null, drafts: [], canManage: false, profileId: 0 };
  let token = '';
  let legacy = false;
  let projects: Project[] = [];
  let selected = '';
  let busy = false;
  let editing = false;
  let error = '';
  export let localLists: string;
  export let defaultConnectionId: number | null;

  function post<T>(action: string, body: unknown) {
    return desktopRequest<T>('/desktop/tasks/' + action, { method: 'POST', body: JSON.stringify(body) });
  }
  async function load() {
    state = await desktopRequest<State>('/desktop/tasks');
    editing = state.canManage && !state.project;
  }
  async function run(action: () => Promise<void>) {
    busy = true;
    error = '';
    try { await action(); }
    catch (e) { error = e instanceof Error ? e.message : String(e); }
    finally { busy = false; }
  }
  function clearForm() { token = ''; projects = []; selected = ''; legacy = false; }
  async function selectProfile(id: number) {
    clearForm();
    state = await post<State>('profile', { profileId: id });
    editing = !state.project;
  }
  async function getProjects() {
    projects = await post<Project[]>('projects', { token, legacy });
    selected = '';
    if (!projects.length) error = 'Lege in Super Productivity zunächst ein Projekt an.';
  }
  async function connect() {
    state = await post<State>('connect', { token, legacy, projectId: selected, profileId: state.profileId });
    clearForm();
    editing = false;
  }
  async function disconnect() {
    state = await post<State>('disconnect', { profileId: state.profileId });
    clearForm();
    editing = true;
  }
  async function send(draft: Draft) {
    if (draft.uncertain && !window.confirm('Prüfe zuerst in Super Productivity, ob die Aufgabe schon existiert. Erneut senden?')) return;
    try { await post('send', { id: draft.id, reviewed: draft.uncertain }); }
    finally { await load(); }
  }
  async function discard(draft: Draft) {
    if (!window.confirm('Diesen lokalen Entwurf verwerfen?')) return;
    await post('discard', { id: draft.id });
    await load();
  }
  onMount(() => { void run(load); });
</script>

<section class="space-y-3 rounded-xl border border-white/15 p-4">
  <h3 class="font-semibold">Aufgaben mit Super Productivity</h3>
  {#if state.canManage && state.profiles && state.profiles.length > 1}
    <label class="block text-sm">Freigabe für Dashbo-Profil
      <select class="mt-1 block w-full rounded-lg bg-zinc-800" value={state.profileId} disabled={busy}
        on:change={(event) => run(() => selectProfile(Number(event.currentTarget.value)))}>
        {#each state.profiles as profile (profile.id)}
          <option value={profile.id}>{profile.family || 'Familie'} · {profile.name || profile.email} ({profile.email})</option>
        {/each}
      </select>
    </label>
  {/if}
  {#if editing}
    <p class="text-sm text-white/70">Öffne Super Productivity auf diesem PC und aktiviere unter Einstellungen → Sonstiges die lokale REST-API. Wähle das Projekt, das dieses Dashbo-Profil anzeigen und bearbeiten darf.</p>
    <label class="flex items-center gap-2 text-sm"><input type="checkbox" bind:checked={legacy} on:change={() => { token = ''; projects = []; selected = ''; }} /> Ältere Desktop-App ohne Zugriffsschlüssel (18.12)</label>
    {#if legacy}
      <p class="text-xs text-white/65">Diese Version unterstützt den geplanten Tag. Zum Ändern einer separaten Fälligkeit brauchst du eine neuere Version mit Zugriffsschlüssel.</p>
    {:else}
      <label class="block text-sm">Zugriffsschlüssel
        <input class="mt-1 block w-full rounded-lg bg-white/10" type="password" autocomplete="off" bind:value={token} on:input={() => { projects = []; selected = ''; }} />
      </label>
    {/if}
    <button type="button" class="rounded-lg bg-white/15 px-3 py-2 text-sm" disabled={busy || (!legacy && !token.trim())} on:click={() => run(getProjects)}>Projekte laden</button>
    {#if projects.length}
      <label class="block text-sm">Freigegebenes Projekt
        <select class="mt-1 block w-full rounded-lg bg-zinc-800" bind:value={selected}>
          <option value="" disabled>Projekt wählen</option>
          {#each projects as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
        </select>
      </label>
      <button type="button" class="rounded-lg bg-emerald-700 px-3 py-2 text-sm" disabled={busy || !selected} on:click={() => run(connect)}>Projekt verbinden</button>
    {/if}
    {#if state.project}<button type="button" class="px-3 py-2 text-sm" disabled={busy} on:click={() => { clearForm(); editing = false; }}>Abbrechen</button>{/if}
    <p class="text-xs text-white/65">Für Aufgaben vom Handy richte in Super Productivity auf beiden Geräten denselben Sync-Dienst ein, etwa SuperSync oder Nextcloud. Der Sync umfasst den ganzen Super-Productivity-Datenbestand.</p>
  {:else if state.project}
    <p class="text-sm">Verbundenes Projekt <strong>{state.project.name}</strong></p>
    {#if state.canManage}
      <button type="button" class="rounded-lg bg-white/15 px-3 py-2 text-sm" disabled={busy} on:click={() => { editing = true; error = ''; }}>Verbindung ändern</button>
      <button type="button" class="px-3 py-2 text-sm" disabled={busy} on:click={() => run(disconnect)}>Trennen</button>
    {/if}
  {:else if state.profileId && !state.canManage}
    <p class="text-sm text-white/65">Für dein Profil ist noch kein Aufgabenprojekt freigegeben. Der Dashbo-Hauptadmin kann es hier zuordnen.</p>
  {/if}
  {#if state.drafts.length}
    <h4 class="text-sm font-semibold">Lokale Entwürfe für {state.project?.name}</h4>
    {#each state.drafts as draft (draft.id)}
      <div class="space-y-1 border-t border-white/10 pt-2 text-sm">
        <strong>{draft.title}</strong>
        <p class="text-xs text-white/65">{draft.uncertain ? 'Empfang unbestätigt. Bitte das Projekt vor dem erneuten Senden prüfen.' : 'Wartet auf Übertragung.'}</p>
        <button type="button" class="rounded-lg bg-white/15 px-2 py-1" disabled={busy} on:click={() => run(() => send(draft))}>Übertragen</button>
        <button type="button" class="px-2 py-1" disabled={busy} on:click={() => run(() => discard(draft))}>Entwurf verwerfen</button>
      </div>
    {/each}
  {/if}
  {#if state.ownProfile}
    <details class="space-y-2 border-t border-white/10 pt-2">
      <summary class="cursor-pointer text-sm">Lokale Dashbo-Aufgabenlisten</summary>
      <label class="block text-sm">Sichtbare Listen, eine pro Zeile
        <textarea class="mt-1 block w-full rounded-lg bg-white/10" rows="3" placeholder="Dashbo" bind:value={localLists}></textarea>
      </label>
      <label class="flex items-center gap-2 text-sm"><input type="checkbox" checked={defaultConnectionId === -1} on:change={e => defaultConnectionId = e.currentTarget.checked ? -1 : null} /> Neue Aufgaben standardmäßig lokal anlegen</label>
    </details>
  {/if}
  {#if error}<p role="alert" class="text-sm text-rose-300">{error}</p>{/if}
</section>
