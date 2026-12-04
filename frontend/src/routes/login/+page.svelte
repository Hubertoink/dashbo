<script lang="ts">
  import { onMount } from 'svelte';
  import AuthScreen from '$lib/components/AuthScreen.svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/stores';
  import { login, setToken } from '$lib/api';
  import { normalizeNextPath, resolveStoredUser } from '$lib/auth';

  import { isDesktop, desktopRequest } from '$lib/desktop';
  let firstProfile = false;
  let identifier = '';
  let password = '';
  let error: string | null = null;
  let loading = false;

  $: nextPath = normalizeNextPath($page.url.searchParams.get('next'));
  $: forceLogin = $page.url.searchParams.get('force') === '1';

  onMount(() => {
    void (async () => {
      if (isDesktop()) firstProfile = await desktopRequest<boolean>('/desktop/first-run');
      if (forceLogin) {
        setToken(null);
        return;
      }

      if (await resolveStoredUser()) {
        await goto(nextPath);
      }
    })();
  });

  async function doLogin() {
    if (loading) return;
    error = null;
    loading = true;
    try {
      const res = await login(identifier, password);
      setToken(res.token);
      if (isDesktop()) window.location.replace(nextPath);
      else await goto(nextPath);
    } catch {
      error = 'Login fehlgeschlagen';
    } finally {
      loading = false;
    }
  }
</script>

<AuthScreen title="Anmelden">
  <form on:submit|preventDefault={doLogin}>
    <label>E-Mail oder Benutzername
      <input bind:value={identifier} autocomplete="username" autocapitalize="none" spellcheck="false" required />
    </label>
    <label>Passwort
      <input bind:value={password} type="password" autocomplete="current-password" required />
    </label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <button type="submit" disabled={loading}>{loading ? 'Anmelden…' : 'Anmelden'}</button>
  </form>
  {#if isDesktop()}
    {#if firstProfile}<div class="links"><a href="/register">Erstes lokales Familienprofil anlegen</a></div>{/if}
  {:else}
    <div class="links"><a href="/forgot-password">Passwort vergessen?</a><span>Registrierung nur per Einladung</span></div>
  {/if}
</AuthScreen>
