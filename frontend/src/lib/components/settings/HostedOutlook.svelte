<script lang="ts">
  import { onMount } from 'svelte';
  import { desktopRequest } from '$lib/desktop';

  type Status = { linked: boolean; email?: string; calendarId?: number; expiresAt?: string; needsLogin?: boolean; canConnectOutlook?: boolean; error?: string };
  let status: Status = { linked: false };
  let email = '';
  let password = '';
  let busy = false;
  let notice = '';
  let error = '';

  async function refresh() {
    try { status = await desktopRequest<Status>('/outlook/dashbohub'); }
    catch (e) { error = String(e); }
  }
  onMount(() => { void refresh(); });
  async function operate(action: 'login' | 'connect' | 'disconnect') {
    if (busy) return;
    error = '';
    notice = '';
    busy = true;
    try {
      if (action === 'login') {
        const body = JSON.stringify({ email: status.needsLogin ? status.email : email.trim(), password });
        password = '';
        status = await desktopRequest<Status>('/outlook/dashbohub/login', { method: 'POST', body });
      } else if (action === 'disconnect') {
        status = await desktopRequest<Status>('/outlook/dashbohub', { method: 'DELETE' });
        email = '';
        password = '';
      } else {
        await desktopRequest('/outlook/dashbohub/connect', { method: 'POST' });
        notice = 'Schließe die Microsoft-Anmeldung im Browser ab. Der Webkalender übernimmt die Verbindung.';
      }
      if (action !== 'connect') window.dispatchEvent(new Event('family-calendar-changed'));
    } catch (e) { error = e instanceof Error ? e.message : String(e); }
    finally { busy = false; }
  }
</script>

<div class="mb-4 space-y-3 rounded-lg border border-white/10 p-3" id="outlook-dashbohub">
  <div>
    <h3 class="font-medium">Familien-Webkalender und Outlook über dashbohub.de</h3>
    <p class="mt-1 text-xs text-white/60">Verbinde dieses Profil mit deinem Familien-Webkalender. Neue Termine werden dann standardmäßig online für die Familie gespeichert. Verbundene Outlook-Kalender erscheinen zur Ansicht.</p>
  </div>
  {#if status.linked}
    <p class="text-sm">{status.email} · Familien-Webkalender {status.calendarId}</p>
    {#if status.needsLogin}<p class="text-xs text-amber-200">Bitte melde dich erneut bei dashbohub.de an.</p>
    {:else if status.error}<p class="text-xs text-amber-200">{status.error}</p>{/if}
    <div class="flex flex-wrap gap-2">
      {#if status.canConnectOutlook && !status.needsLogin}
        <button class="rounded bg-white/15 px-3 py-2 text-sm" disabled={busy} on:click={() => operate('connect')}>Outlook-Konto im Webkalender verbinden</button>
      {/if}
      <button class="rounded bg-white/10 px-3 py-2 text-sm" disabled={busy} on:click={() => operate('disconnect')}>Webkonto von diesem Profil trennen</button>
    </div>
  {/if}
  {#if !status.linked || status.needsLogin}
    <form class="grid gap-2 sm:grid-cols-2" on:submit|preventDefault={() => operate('login')}>
      {#if !status.needsLogin}
        <label class="text-xs">E-Mail bei dashbohub.de
          <input type="email" required autocomplete="off" class="mt-1 w-full rounded bg-black/30 p-2 text-sm" bind:value={email} />
        </label>
      {/if}
      <label class="text-xs">Passwort bei dashbohub.de
        <input type="password" required autocomplete="off" class="mt-1 w-full rounded bg-black/30 p-2 text-sm" bind:value={password} />
      </label>
      <p class="text-xs text-white/55 sm:col-span-2">Mit der Anmeldung sendest du diese Zugangsdaten an dashbohub.de. Dashbo legt den Sitzungsschlüssel im Schlüsselspeicher des Betriebssystems ab.</p>
      <button class="w-fit rounded bg-white/20 px-3 py-2 text-sm" disabled={busy}>{busy ? 'Verbinde …' : 'Webkalender für dieses Profil verbinden'}</button>
    </form>
  {/if}
  {#if error}<p class="text-xs text-rose-300" role="alert">{error}</p>{/if}
  {#if notice}<p class="text-xs text-white/70" role="status">{notice}</p>{/if}
</div>
