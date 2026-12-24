<script lang="ts">
import { onMount } from 'svelte';
import { goto } from '$app/navigation';
import { auth, setup } from '#lib/adapters/index.ts';
import Button from '#lib/components/Button.svelte';

let ready = $state(false);

onMount(() => {
  if (!auth.signedIn()) {
    void goto('/login', { replaceState: true });

    return;
  }

  if (!setup.state().done) {
    void goto('/onboarding', { replaceState: true });

    return;
  }

  ready = true;
});

async function signOut() {
  await auth.signOut();
  await goto('/login', { replaceState: true });
}
</script>

{#if ready}
  <main class="home">
    <h1>dune</h1>
    <a href="/__design_kit">design kit</a>
    <Button onclick={signOut}>Sign out</Button>
  </main>
{/if}

<style>
  .home {
    display: grid;
    justify-items: start;
    gap: var(--space-4);
    padding: var(--space-7);
  }
</style>
