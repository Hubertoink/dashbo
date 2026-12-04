<script lang="ts">
  import LoginWarpEcho from '$lib/components/LoginWarpEcho.svelte';
  import House from '@lucide/svelte/icons/house';
  export let title: string;
  export let description = '';
</script>

<svelte:head><title>{title} · Dashbohub</title></svelte:head>

<main>
  <LoginWarpEcho />
  <section aria-labelledby="auth-title">
    <div class="brand"><House size={16} strokeWidth={1.6} aria-hidden="true" />Dashbohub</div>
    <h1 id="auth-title">{title}</h1>
    {#if description}<p class="description">{description}</p>{/if}
    <slot />
  </section>
</main>

<style>
  main {
    position: relative; isolation: isolate; display: grid; place-items: center;
    min-height: calc(100dvh - var(--window-bar-height, 0px));
    padding: max(24px, env(safe-area-inset-top)) 18px max(24px, env(safe-area-inset-bottom));
    color: #fafafa; background: #101013; color-scheme: dark;
  }
  section {
    position: relative; width: min(100%, 380px); padding: clamp(24px, 4vw, 36px);
    border-radius: 22px; background: rgb(16 16 19 / 90%);
    border: 1px solid rgb(255 255 255 / 8%);
  }
  .brand { display: flex; align-items: center; gap: 8px; font-size: 13px; font-weight: 580; color: #c8c6ce; }
  h1 { margin: 20px 0 24px; font-size: clamp(30px, 4vw, 38px); line-height: 1.08; letter-spacing: -.045em; font-weight: 540; }
  h1:has(+ p) { margin-bottom: 10px; }
  .description { margin: 0 0 22px; color: #c5c3cb; font-size: 14px; line-height: 1.45; }
  section :global(form) { display: grid; gap: 18px; }
  section :global(label) { display: grid; gap: 3px; font-size: 13px; color: #c5c3cb; }
  section :global(input) {
    width: 100%; min-width: 0; min-height: 36px; padding: 3px 0 6px; border: 0; border-radius: 0;
    border-bottom: 1px solid #ffffff46; background: transparent; color: #fff; font: inherit; font-size: 16px;
  }
  section :global(input:focus) { border-bottom-color: #fafafa; outline: 0; box-shadow: none; }
  section :global(button) {
    min-height: 44px; margin-top: 6px; border-radius: 24px; background: #f5f5f4; color: #141416;
    font-weight: 600; font-size: 15px;
  }
  section :global(button:hover:not(:disabled)) { background: white; }
  section :global(button:disabled) { opacity: .65; }
  section :global(:is(a, button):focus-visible) { outline: 2px solid #fff; outline-offset: 4px; }
  section :global(.links) { display: flex; flex-wrap: wrap; align-items: center; gap: 5px 16px; margin-top: 16px; font-size: 13px; }
  section :global(.links a) { padding-block: 4px; color: #dddbe2; text-underline-offset: 4px; text-decoration: underline; text-decoration-color: #ffffff4d; }
  section :global(.links a:hover) { color: white; text-decoration-color: currentColor; }
  section :global(.links span) { color: #aaa7b0; }
  section :global(.error) { margin: 0; color: #ffabaa; font-size: 14px; }
</style>
