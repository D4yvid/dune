<script lang="ts">
import { goto } from '$app/navigation';
import { auth, setup } from '#lib/adapters/index.ts';
import LoginForm from '#lib/components/LoginForm.svelte';
import BaseShell from '#lib/shell/BaseShell.svelte';

async function login(password: string) {
  const result = await auth.login(password);

  if (!result.ok) return result.code;

  await goto(setup.state().done ? '/' : '/onboarding', { replaceState: true });

  return null;
}
</script>

<svelte:head><title>Sign in · dune</title></svelte:head>

<BaseShell>
  <main class="page">
    <LoginForm onsubmit={login} />
  </main>
</BaseShell>

<style>
  .page {
    display: grid;
    /* Centred while it fits; on a short screen it scrolls from its top. */
    place-items: safe center;
    overflow-y: auto;
    padding: var(--space-7);
    padding-bottom: calc(var(--space-7) + var(--pwa-safe-bottom, 0px));
  }
</style>
