<script lang="ts">
  import { desktopRequest } from '$lib/desktop';
  import { createUser, listUsers, resetUserPassword, deleteUser, setToken, type MeDto, type UserDto } from '$lib/api';
  import { settingsDraft } from '$lib/settingsDraft';
  const draft = settingsDraft();
  export let me: MeDto | null = null;
  let name = '', email = '', password = '', newFamily = false, message = '', busy = false;
  let users: UserDto[] = [];
  let selected = 0, replacement = '';
  async function loadUsers() {
    try {users = await listUsers();} catch(e) {message = String(e);}
  }
  async function manage(remove: boolean) {
    const target = users.find(u => u.id === selected);
    if (!target || busy) return;
    if (remove && !window.confirm(`Profil „${target.name}“ mit persönlichen Aufgaben, Notizen und Bildern löschen?`)) return;
    busy = true;
    try {
      if(remove) await deleteUser(selected);
      else await resetUserPassword(selected, replacement);
      selected = 0; replacement = ''; await loadUsers();
      message = remove ? 'Profil gelöscht.' : 'Neues Passwort gespeichert.';
    } catch(e) {message = String(e);} finally {busy = false;}
  }
  async function add() {
    busy = true;
    try {
      await createUser({ name, email, password, isAdmin: newFamily });
      await loadUsers(); message = 'Profil angelegt.';
      name = email = password = ''; newFamily = false;
    } catch (e) { message = String(e); } finally { busy = false; }
  }
  async function logout() {
    if (busy || !(await draft.allowLeave())) return;
    busy = true;
    try {
      await desktopRequest('/auth/logout', {method:'POST'});
      setToken(null);
      window.location.replace('/login');
    } catch (e) { message = String(e); busy = false; }
  }
</script>

{#if me}
<section class="mb-8" aria-labelledby="local-profiles-heading">
  <h2 id="local-profiles-heading" class="mb-4 text-lg font-semibold text-white/90">Lokale Profile</h2>
  <div class="profile-card">
    <div class="identity">
      <span class="avatar" aria-hidden="true">{Array.from((me.name || me.email).trim())[0]?.toLocaleUpperCase()}</span>
      <div class="identity-text"><strong>{me.name || me.email}</strong>{#if me.name}<small>{me.email}</small>{/if}</div>
      <button class="secondary" disabled={busy} on:click={logout}>Profil wechseln</button>
    </div>
    {#if me.isAdmin}
      <details>
        <summary>Profil anlegen</summary>
        <form class="fields" on:submit|preventDefault={add}>
          <label>Name<input required autocomplete="off" bind:value={name} /></label>
          <label>E-Mail<input type="email" required autocomplete="off" bind:value={email} /></label>
          <label class="wide">Passwort<input type="password" minlength="6" required autocomplete="new-password" bind:value={password} /></label>
          {#if me.isSuperAdmin}
            <label class="wide family"><input type="checkbox" bind:checked={newFamily} /> Eigene Familie mit Adminrechten</label>
          {/if}
          <div class="wide actions"><button class="dashbo-primary" disabled={busy}>Profil anlegen</button></div>
        </form>
      </details>
      <details on:toggle={e => { if (e.currentTarget.open) void loadUsers(); }}>
        <summary>Familienprofile verwalten</summary>
        <div class="fields">
          <label class="wide">Familienprofil
            <select bind:value={selected}>
              <option value={0}>Profil wählen</option>
              {#each users.filter(u => u.id !== me?.id && !u.isAdmin) as user}<option value={user.id}>{user.name} · {user.email}</option>{/each}
            </select>
          </label>
          {#if selected}
            <label class="wide">Neues Passwort<input type="password" autocomplete="new-password" bind:value={replacement} /></label>
            <div class="wide actions">
              <button class="secondary" disabled={busy || replacement.length < 6} on:click={() => manage(false)}>Passwort zurücksetzen</button>
              <button class="danger" disabled={busy} on:click={() => manage(true)}>Profil löschen</button>
            </div>
          {/if}
        </div>
      </details>
    {/if}
    {#if message}<p class="notice" role="status">{message}</p>{/if}
  </div>
</section>
{/if}

<style>
  .profile-card { overflow: hidden; border: 1px solid #ffffff1a; border-radius: .75rem; background: #ffffff0d; }
  .identity { display: flex; align-items: center; gap: .75rem; padding: 1rem; background: #ffffff0c; }
  .avatar { display: grid; flex: none; place-items: center; width: 42px; height: 42px; border: 1px solid color-mix(in srgb, var(--dashbo-accent) 42%, transparent); border-radius: .75rem; color: var(--dashbo-accent-light); background: color-mix(in srgb, var(--dashbo-accent) 18%, transparent); font-size: 19px; font-weight: 600; }
  .identity-text { min-width: 0; flex: 1; }
  .identity-text strong, .identity-text small { display: block; overflow-wrap: anywhere; }
  .identity-text strong { font-size: .95rem; }
  .identity-text small { color: #ffffff99; font-size: .8rem; }
  button { min-height: 42px; padding: .5rem .85rem; border-radius: .6rem; font-size: .84rem; font-weight: 550; }
  .secondary { border: 1px solid #ffffff1c; background: #ffffff0c; }
  .secondary:hover { background: #ffffff16; }
  .danger { color: #ffa9b1; background: #ec687214; }
  button:disabled { opacity: .5; }
  details { border-top: 1px solid #ffffff17; }
  summary { display: flex; align-items: center; justify-content: space-between; min-height: 48px; padding: .6rem 1rem; cursor: pointer; font-size: .88rem; font-weight: 500; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  summary::after { content: ''; width: 8px; height: 8px; margin-right: .4rem; border-right: 1.5px solid #aaa; border-bottom: 1.5px solid #aaa; transform: rotate(45deg); }
  details[open] > summary::after { transform: rotate(225deg); }
  .fields { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: .75rem; padding: .25rem 1rem 1rem; }
  .fields label { display: grid; gap: .3rem; color: #ffffffb8; font-size: .8rem; }
  .fields input:not([type=checkbox]), select { width: 100%; min-height: 42px; border: 1px solid #ffffff26; border-radius: .55rem; background-color: #262628; color: white; }
  .wide { grid-column: 1 / -1; }
  .fields .family, .actions { display: flex; flex-wrap: wrap; align-items: center; gap: .65rem; }
  .family { min-height: 38px; }
  .family input { width: 18px; height: 18px; border-radius: .3rem; color: var(--dashbo-accent); }
  .notice { margin: 0 1rem .75rem; color: var(--dashbo-accent-light); font-size: .82rem; }
  @media (max-width: 480px) { .fields { grid-template-columns: 1fr; } .identity { flex-wrap: wrap; } }
</style>
