<script lang="ts">
import type { Conversation } from '../adapters/conversations.ts';
import { groupByDate } from '../adapters/date-groups.ts';
import Badge from '../components/Badge.svelte';
import SectionHeader from '../components/SectionHeader.svelte';
import SidebarItem from '../components/SidebarItem.svelte';

let {
  conversations,
  activeId,
  now,
  inbox = 0,
}: {
  conversations: Conversation[];
  /** A conversation id, 'new' or 'inbox'. */
  activeId: string | null;
  now: number;
  /** Open inbox items across every project. */
  inbox?: number;
} = $props();

const groups = $derived(groupByDate(conversations, now));
</script>

<nav class="list" aria-label="Conversations">
  <SidebarItem icon="message" href="/new-chat" active={activeId === 'new'}>New chat</SidebarItem>
  <SidebarItem icon="inbox" href="/inbox" active={activeId === 'inbox'}>
    Inbox
    {#snippet badge()}{#if inbox > 0}<Badge tone="red">{inbox}</Badge>{/if}{/snippet}
  </SidebarItem>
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
