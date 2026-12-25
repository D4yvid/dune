<script lang="ts">
import { onMount, type Snippet } from 'svelte';
import { goto } from '$app/navigation';
import { page } from '$app/state';
import { auth, conversations, projects, setup } from '#lib/adapters/index.ts';
import { railActive } from '#lib/shell/active.ts';
import AppShell from '#lib/shell/AppShell.svelte';
import ConversationList from '#lib/shell/ConversationList.svelte';
import SettingsNav from '#lib/shell/SettingsNav.svelte';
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

  return conversations.subscribe(() => revision++);
});

let revision = $state(0);
const chats = $derived.by(() => {
  void revision;

  return conversations.list();
});
const chatId = $derived(page.route.id === '/(app)/new-chat' ? 'new' : (page.params.id ?? null));

const active = $derived(railActive(page.route.id, page.params));
</script>

{#if ready}
  <AppShell narrow={viewport.narrow} pushed={page.data.pushed === true} onback={() => history.back()}>
    {#snippet rail()}
      <Rail projects={projects.list()} {active} />
    {/snippet}
    {#snippet sidebar()}
      {#if active === 'home'}
        <ConversationList conversations={chats} activeId={chatId} now={Date.now()} />
      {:else if active === 'settings'}
        <SettingsNav activeId={page.params.section ?? null} />
      {:else}
        <p class="none">Nothing here yet.</p>
      {/if}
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
