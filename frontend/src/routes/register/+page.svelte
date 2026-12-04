<script lang="ts">
  import AuthScreen from '$lib/components/AuthScreen.svelte';
  import { goto } from '$app/navigation';
  import { register, setToken } from '$lib/api';

  let email = '';
  let name = '';
  let password = '';
  let password2 = '';

  let busy = false;
  let error: string | null = null;

  async function submit() {
    if (busy) return;
    error = null;

    if (!email.includes('@')) {
      error = 'Bitte eine gültige E-Mail eingeben.';
      return;
    }
    if (name.trim().length < 1) {
      error = 'Bitte einen Namen eingeben.';
      return;
    }
    if (password.length < 6) {
      error = 'Passwort: mindestens 6 Zeichen.';
      return;
    }
    if (password !== password2) {
      error = 'Passwörter stimmen nicht überein.';
      return;
    }

    busy = true;
    try {
      const res = await register(email.trim(), name.trim(), password);
      setToken(res.token);
      await goto('/settings');
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      error = msg.includes('email_in_use') ? 'Diese E-Mail ist bereits registriert.' : 'Registrierung fehlgeschlagen.';
    } finally {
      busy = false;
    }
  }
</script>

<AuthScreen title="Registrieren" description="Du erstellst einen Familienkalender und verwaltest ihn als Admin.">
  <form on:submit|preventDefault={submit}>
    <label>E-Mail
      <input type="email" bind:value={email} autocomplete="email" autocapitalize="none" spellcheck="false" required />
    </label>
    <label>Name
      <input bind:value={name} autocomplete="name" required />
    </label>
    <label>Passwort
      <input type="password" bind:value={password} autocomplete="new-password" required />
    </label>
    <label>Passwort wiederholen
      <input type="password" bind:value={password2} autocomplete="new-password" required />
    </label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <button type="submit" disabled={busy}>{busy ? 'Bitte warten…' : 'Registrieren'}</button>
  </form>
  <div class="links"><a href="/login">Zurück zum Login</a></div>
</AuthScreen>
