<script lang="ts">
import type { Conversation } from '../adapters/conversations.ts';
import { groupByDate } from '../adapters/date-groups.ts';
import SectionHeader from '../components/SectionHeader.svelte';
import SidebarItem from '../components/SidebarItem.svelte';

let {
  conversations,
  activeId,
  now,
}: { conversations: Conversation[]; activeId: string | null; now: number } = $props();

const groups = $derived(groupByDate(conversations, now));
</script>

<nav class="list" aria-label="Conversations">
  <SidebarItem icon="message" href="/new-chat" active={activeId === 'new'}>New chat</SidebarItem>
  {#each groups as group (group.label)}
    <SectionHeader>{group.label}</SectionHeader>
    {#each group.items as conversation (conversation.id)}
      <SidebarItem href="/c/{conversation.id}" active={activeId === conversation.id} title={conversation.title}>
        {conversation.title}
      </SidebarItem>
    {/each}
  {:else}
    <p class="none">No conversations yet</p>
  {/each}
</nav>

<style>
  .list {
    display: grid;
    align-content: start;
    padding: var(--space-4) 0;
  }

  .none {
    padding: var(--space-4) var(--space-6);
    color: var(--grey-dim);
    font-size: var(--text-small);
  }
</style>
