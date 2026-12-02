<script lang="ts">
  import { settingsDraft } from '$lib/settingsDraft';
  const draft = settingsDraft();
  type Credentials = {outlookClientId: string; googleClientId: string; googleClientSecret: string};
  import { onMount } from 'svelte';
  import { desktopRequest, isDesktop } from '$lib/desktop';
  import type {
    CalendarProviderSyncTargetDto,
    CalendarSyncFeedDto,
    CalendarSyncProvider,
    GoogleConnectionDto,
    OutlookConnectionDto
  } from '$lib/api';

  export let authed: boolean;
  export let isAdmin: boolean;
  export let calendarSyncFeed: CalendarSyncFeedDto | null;
  export let calendarSyncBusy: boolean;
  export let calendarSyncError: string | null;
  export let calendarProviderSyncTargets: CalendarProviderSyncTargetDto[];
  export let calendarProviderSyncBusy: boolean;
  export let calendarProviderSyncError: string | null;
  export let outlookConnections: OutlookConnectionDto[];
  export let googleConnections: GoogleConnectionDto[];

  export let doEnableCalendarSyncFeed: () => void | Promise<void>;
  export let doRegenerateCalendarSyncFeed: () => void | Promise<void>;
  export let doDisableCalendarSyncFeed: () => void | Promise<void>;
  export let copyCalendarSyncUrl: (kind: 'webcal' | 'https') => void | Promise<void>;
  export let doOutlookConnect: () => void | Promise<void>;
  export let doGoogleConnect: () => void | Promise<void>;
  export let doEnableDirectCalendarSync: (provider: CalendarSyncProvider, connectionId: number) => void | Promise<void>;
  export let doSyncDirectCalendarTarget: (targetId: number) => void | Promise<void>;
  export let doDisableDirectCalendarTarget: (targetId: number) => void | Promise<void>;

  $: feedEnabled = Boolean(calendarSyncFeed?.enabled && calendarSyncFeed?.url);
  $: displayUrl = calendarSyncFeed?.url || calendarSyncFeed?.webcalUrl || '';

  let desktop = false;
  let outlookClientId = '';
  let googleClientId = '';
  let googleClientSecret = '';
  let googleHasSecret = false;
  let canEdit = false;
  let configMessage = '';
  let exportError = '';


  onMount(() => { desktop = isDesktop(); });
  async function loadConfig() {
    try {
      const value = await desktopRequest<{ outlookClientId: string | null; googleClientId: string | null; googleHasSecret: boolean; canEdit: boolean }>('/calendar-sync/config');
      const saved = draft.hydrate('calendarCredentials', {
        outlookClientId: value.outlookClientId ?? '', googleClientId: value.googleClientId ?? '', googleClientSecret: ''
      });
      ({outlookClientId, googleClientId, googleClientSecret} = saved);
      googleHasSecret = value.googleHasSecret;
      canEdit = value.canEdit;
    } catch (error) { configMessage = String(error); }
  }
  async function persistCredentials(credentials: Credentials) {
    await desktopRequest('/calendar-sync/config', {method:'PUT', body:JSON.stringify(credentials)});
    if (credentials.googleClientSecret) googleHasSecret = true;
    if (outlookClientId === credentials.outlookClientId && googleClientId === credentials.googleClientId &&
        googleClientSecret === credentials.googleClientSecret) {
      // The OS credential vault owns the secret after the write.
      draft.forget('calendarCredentials');
      const stored = {...credentials, googleClientSecret: ''};
      draft.track('calendarCredentials', 'Kalender-Zugangsdaten', stored, stored, persistCredentials);
      googleClientSecret = '';
    }
  }
  $: if (canEdit) draft.field('calendarCredentials', 'Kalender-Zugangsdaten',
    {outlookClientId, googleClientId, googleClientSecret}, persistCredentials);

  async function exportCalendar() {
    exportError = '';
    try {
      const { ics } = await desktopRequest<{ ics: string }>('/calendar-sync/export');
      const url = URL.createObjectURL(new Blob([ics], { type: 'text/calendar;charset=utf-8' }));
      const link = document.createElement('a');
      link.href = url;
      link.download = 'Dashbo.ics';
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 10000);
    } catch (error) { exportError = String(error); }
  }

  function providerLabel(provider: CalendarSyncProvider | string): string {
    return provider === 'google' ? 'Google' : 'Outlook';
  }

  function targetFor(provider: CalendarSyncProvider, connectionId: number): CalendarProviderSyncTargetDto | null {
    return calendarProviderSyncTargets.find((target) => target.provider === provider && target.providerConnectionId === connectionId) ?? null;
  }

  function connectionLabel(connection: OutlookConnectionDto | GoogleConnectionDto): string {
    if (connection.displayName && connection.email && connection.displayName !== connection.email) return `${connection.displayName} (${connection.email})`;
    return connection.displayName || connection.email || `Konto ${connection.id}`;
  }

  function formatSyncDate(value: string | null | undefined): string {
    if (!value) return '';
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return '';
    return date.toLocaleString('de-DE', { dateStyle: 'medium', timeStyle: 'short' });
  }
</script>

<div class="bg-white/5 rounded-xl p-4" id="section-calendar-sync">
  <div class="flex items-center justify-between gap-3 mb-3">
    <div>
      <div class="font-medium">Kalender-Synchronisierung</div>
      <div class="text-xs text-white/45 mt-0.5">Outlook · Google · Apple Calendar</div>
    </div>
    <div class="text-xs rounded-full px-2 py-1 {feedEnabled ? 'bg-emerald-400/15 text-emerald-200' : 'bg-white/10 text-white/45'}">
      {feedEnabled ? 'Aktiv' : 'Aus'}
    </div>
  </div>

  {#if !authed}
    <div class="text-white/40 text-sm">Login erforderlich</div>
  {:else if !isAdmin}
    <div class="text-white/50 text-sm">Nur Admins können den Kalender-Feed verwalten.</div>
  {:else}
    {#if desktop}
      <div class="mb-3 space-y-2 text-sm text-white/70">
        <button class="h-9 rounded-lg bg-white/10 px-3 hover:bg-white/15" on:click={exportCalendar}>Kalenderdatei exportieren (.ics)</button>
        {#if exportError}<p class="text-rose-300">{exportError}</p>{/if}
        <p class="text-xs">Der Abofeed ist auf diesem PC erreichbar, solange Dashbo läuft. Für externe Kalender-Apps benötigt der Feed eine erreichbare HTTPS-Adresse.</p>
        <details on:toggle={(event) => { if (event.currentTarget.open) void loadConfig(); }}>
          <summary class="cursor-pointer">Desktop-Anmeldung für Outlook und Google einrichten</summary>
          <fieldset class="mt-2 grid gap-2" disabled={!canEdit}>
            <label>Microsoft-Anwendungs-ID <input class="block w-full rounded bg-black/30 p-2" bind:value={outlookClientId} /></label>
            <p class="text-xs">In Microsoft Entra die Plattform „Mobile und Desktopanwendungen“ mit Rückleitung an http://localhost registrieren.</p>
            <label>Google-Client-ID <input class="block w-full rounded bg-black/30 p-2" bind:value={googleClientId} /></label>
            <label>Google-Client-Secret <input class="block w-full rounded bg-black/30 p-2" type="password" autocomplete="off" placeholder={googleHasSecret ? 'Im Schlüsselspeicher gespeichert' : ''} bind:value={googleClientSecret} /></label>
            <p class="text-xs">In Google Cloud einen OAuth-Client vom Typ „Desktop-App“ mit aktivierter Calendar API verwenden.</p>
            {#if configMessage}<p role="status">{configMessage}</p>{/if}
          </fieldset>
          {#if !canEdit}<p class="text-xs">Der Hauptadmin verwaltet die Desktop-Registrierungen.</p>{/if}
        </details>
      </div>
    {/if}
    {#if feedEnabled}
      <div class="space-y-3">
        <div class="flex items-center gap-2">
          <input
            class="min-w-0 flex-1 h-9 px-3 rounded-lg bg-black/20 border border-white/10 text-xs text-white/70 font-mono"
            readonly
            value={displayUrl}
            aria-label="Kalender-Feed-Link"
          />
          <button
            class="h-9 px-3 rounded-lg bg-white/20 hover:bg-white/25 text-xs font-medium disabled:opacity-50"
            on:click={() => copyCalendarSyncUrl('https')}
            disabled={calendarSyncBusy}
          >
            {desktop ? 'Feed-Adresse kopieren' : 'Outlook/Google kopieren'}
          </button>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <button
            class="h-9 px-3 rounded-lg bg-white/10 hover:bg-white/15 text-xs font-medium disabled:opacity-50"
            on:click={() => copyCalendarSyncUrl('webcal')}
            disabled={calendarSyncBusy}
          >
            Webcal kopieren
          </button>
          <button
            class="h-9 px-3 rounded-lg bg-white/10 hover:bg-white/15 text-xs font-medium disabled:opacity-50"
            on:click={doRegenerateCalendarSyncFeed}
            disabled={calendarSyncBusy}
          >
            Neu generieren
          </button>
          <button
            class="h-9 px-3 rounded-lg bg-rose-500/15 hover:bg-rose-500/20 text-xs font-medium text-rose-100 disabled:opacity-50"
            on:click={doDisableCalendarSyncFeed}
            disabled={calendarSyncBusy}
          >
            Deaktivieren
          </button>
        </div>

        {#if calendarSyncFeed?.updatedAt}
          <div class="text-[11px] text-white/40">Aktualisiert: {formatSyncDate(calendarSyncFeed.updatedAt)}</div>
        {/if}
      </div>
    {:else}
      <div class="flex items-center justify-between gap-3">
        <div class="text-sm text-white/60">Kein Kalender-Feed aktiv</div>
        <button
          class="h-9 px-4 rounded-lg bg-white/20 hover:bg-white/25 text-sm font-medium disabled:opacity-50"
          on:click={doEnableCalendarSyncFeed}
          disabled={calendarSyncBusy}
        >
          {calendarSyncBusy ? 'Aktiviere…' : 'Feed aktivieren'}
        </button>
      </div>
    {/if}

    <div class="mt-3 text-[11px] text-white/45">
      Abonnierte Kalender aktualisieren den Feed selbstständig; das Abrufintervall bestimmt die jeweilige Kalender-App.
    </div>

    {#if calendarSyncError}
      <div class="mt-2 text-red-400 text-xs">{calendarSyncError}</div>
    {/if}

    <div class="mt-4 border-t border-white/10 pt-4">
      <div class="mb-3 flex items-center justify-between gap-3">
        <div>
          <div class="text-sm font-medium text-white/85">Sofort-Sync</div>
          <div class="text-[11px] text-white/45">Spiegelt Dashbo-Termine direkt in eigene Outlook- und Google-Kalender.</div>
        </div>
        <div class="text-xs rounded-full px-2 py-1 {calendarProviderSyncTargets.length > 0 ? 'bg-cyan-400/15 text-cyan-100' : 'bg-white/10 text-white/45'}">
          {calendarProviderSyncTargets.length > 0 ? `${calendarProviderSyncTargets.length} aktiv` : 'Optional'}
        </div>
      </div>

      {#if calendarProviderSyncTargets.length > 0}
        <div class="mb-3 space-y-2">
          {#each calendarProviderSyncTargets as target (target.id)}
            <div class="flex items-center justify-between gap-3 border-t border-white/10 pt-2 first:border-t-0 first:pt-0">
              <div class="min-w-0">
                <div class="text-sm text-white/85 truncate">{providerLabel(target.provider)} · {target.connectionLabel}</div>
                <div class="text-[11px] {target.lastError ? 'text-rose-300' : 'text-white/45'} truncate">
                  {target.lastError ? target.lastError : target.lastSyncedAt ? `Synchronisiert: ${formatSyncDate(target.lastSyncedAt)}` : 'Noch nicht synchronisiert'}
                </div>
              </div>
              <div class="flex shrink-0 items-center gap-2">
                <button
                  class="h-8 px-3 rounded-lg bg-white/10 hover:bg-white/15 text-xs font-medium disabled:opacity-50"
                  on:click={() => doSyncDirectCalendarTarget(target.id)}
                  disabled={calendarProviderSyncBusy}
                >
                  Jetzt syncen
                </button>
                <button
                  class="h-8 px-3 rounded-lg bg-rose-500/15 hover:bg-rose-500/20 text-xs font-medium text-rose-100 disabled:opacity-50"
                  on:click={() => doDisableDirectCalendarTarget(target.id)}
                  disabled={calendarProviderSyncBusy}
                >
                  Entfernen
                </button>
              </div>
            </div>
          {/each}
        </div>
      {/if}

      <div class="space-y-3">
        <div class="flex items-start justify-between gap-3 border-t border-white/10 pt-3">
          <div class="min-w-0">
            <div class="text-sm font-medium text-white/80">Outlook</div>
            <div class="text-[11px] text-white/45">Erstellt einen Kalender „Dashbo“ im verbundenen Outlook-Konto.</div>
          </div>
          <button class="h-8 px-3 rounded-lg bg-white/10 hover:bg-white/15 text-xs font-medium disabled:opacity-50" on:click={doOutlookConnect} disabled={calendarProviderSyncBusy}>
            {desktop ? 'Outlook direkt auf diesem PC verbinden' : 'Outlook verbinden'}
          </button>
        </div>
        {#if outlookConnections.length > 0}
          <div class="space-y-2">
            {#each outlookConnections as connection (connection.id)}
              {@const target = targetFor('outlook', connection.id)}
              <div class="flex items-center justify-between gap-3 text-sm">
                <div class="min-w-0 truncate text-white/65">{connectionLabel(connection)}</div>
                {#if target}
                  <span class="text-xs text-emerald-200">Aktiv</span>
                {:else}
                  <button
                    class="h-8 px-3 rounded-lg bg-white/20 hover:bg-white/25 text-xs font-medium disabled:opacity-50"
                    on:click={() => doEnableDirectCalendarSync('outlook', connection.id)}
                    disabled={calendarProviderSyncBusy}
                  >
                    Aktivieren
                  </button>
                {/if}
              </div>
            {/each}
          </div>
        {/if}

        <div class="flex items-start justify-between gap-3 border-t border-white/10 pt-3">
          <div class="min-w-0">
            <div class="text-sm font-medium text-white/80">Google Calendar</div>
            <div class="text-[11px] text-white/45">Erstellt einen Kalender „Dashbo“ im verbundenen Google-Konto.</div>
          </div>
          <button class="h-8 px-3 rounded-lg bg-white/10 hover:bg-white/15 text-xs font-medium disabled:opacity-50" on:click={doGoogleConnect} disabled={calendarProviderSyncBusy}>
            Google verbinden
          </button>
        </div>
        {#if googleConnections.length > 0}
          <div class="space-y-2">
            {#each googleConnections as connection (connection.id)}
              {@const target = targetFor('google', connection.id)}
              <div class="flex items-center justify-between gap-3 text-sm">
                <div class="min-w-0 truncate text-white/65">{connectionLabel(connection)}</div>
                {#if target}
                  <span class="text-xs text-emerald-200">Aktiv</span>
                {:else}
                  <button
                    class="h-8 px-3 rounded-lg bg-white/20 hover:bg-white/25 text-xs font-medium disabled:opacity-50"
                    on:click={() => doEnableDirectCalendarSync('google', connection.id)}
                    disabled={calendarProviderSyncBusy}
                  >
                    Aktivieren
                  </button>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      </div>

      {#if calendarProviderSyncError}
        <div class="mt-2 text-red-400 text-xs">{calendarProviderSyncError}</div>
      {/if}
    </div>
  {/if}
</div>
