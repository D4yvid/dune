<script lang="ts">
import { onMount, type Snippet } from 'svelte';
import { goto } from '$app/navigation';
import { page } from '$app/state';
import { auth, projects, setup } from '#lib/adapters/index.ts';
import { railActive } from '#lib/shell/active.ts';
import AppShell from '#lib/shell/AppShell.svelte';
import Rail from '#lib/shell/Rail.svelte';
import { viewport } from '#lib/shell/viewport.svelte.ts';

let { children }: { children: Snippet } = $props();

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

const active = $derived(railActive(page.route.id, page.params));
</script>

{#if ready}
  <AppShell narrow={viewport.narrow} pushed={page.data.pushed === true} onback={() => history.back()}>
    {#snippet rail()}
      <Rail projects={projects.list()} {active} />
    {/snippet}
    {#snippet sidebar()}
      <p class="none">Nothing here yet.</p>
    {/snippet}
    {@render children()}
  </AppShell>
{/if}

<style>
  .none {
    padding: var(--space-5);
    color: var(--grey-dim);
  }
</style>
