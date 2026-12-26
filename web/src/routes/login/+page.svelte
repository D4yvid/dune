<script lang="ts">
import { goto } from '$app/navigation';
import { auth, setup } from '#lib/adapters/index.ts';
import LoginForm from '#lib/components/LoginForm.svelte';

async function login(password: string) {
  const result = await auth.login(password);

  if (!result.ok) return result.code;

  await goto(setup.state().done ? '/' : '/onboarding', { replaceState: true });

  return null;
}
</script>

<svelte:head><title>Sign in · dune</title></svelte:head>

<main class="page">
  <LoginForm onsubmit={login} />
</main>

<style>
  .page {
    display: grid;
    place-items: center;
    /* The whole screen, under the status bar and the home indicator too. */
    position: fixed;
    top: 0;
    right: 0;
    left: 0;
    height: var(--pwa-app-h, 100%);
    overflow-y: auto;
    padding-bottom: calc(var(--space-7) + var(--pwa-safe-bottom, 0px));
    padding: var(--space-7);
    padding-top: calc(var(--space-7) + var(--pwa-safe-top, 0px));
    background: var(--bg-dim);
  }
</style>
