<script lang="ts">
import { onMount, tick } from 'svelte';
import { conversations } from '#lib/adapters/index.ts';
import ChatInput from '#lib/components/ChatInput.svelte';
import ChatMessage from '#lib/components/ChatMessage.svelte';
import { agentById } from '#lib/home/agents.ts';

let { id }: { id: string } = $props();

let revision = $state(0);
let waiting = $state(false);
let feed = $state<HTMLElement | null>(null);

onMount(() => conversations.subscribe(() => revision++));

const conversation = $derived.by(() => {
  void revision;

  return conversations.get(id);
});
const messages = $derived.by(() => {
  void revision;

  return conversations.messages(id);
});
const agent = $derived(conversation ? agentById(conversation.agent) : undefined);
const choices = $derived(agent ? [{ id: agent.id, name: agent.name, logo: agent.logo }] : []);

const time = (at: number) =>
  new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });

// Scroll only the feed: scrollIntoView would also scroll the sliding panel's ancestors.
$effect(() => {
  void messages.length;
  void tick().then(() => {
    if (feed) feed.scrollTop = feed.scrollHeight;
  });
});

async function send(body: string) {
  waiting = true;

  try {
    await conversations.send(id, body, () => {});
  } finally {
    waiting = false;
  }
}
</script>

{#if conversation}
  <header class="head">
    {#if agent}<img src={agent.logo} alt="" width="16" height="16" />{/if}
    <h1 class="title">{conversation.title}</h1>
    <span class="who">{agent?.name ?? conversation.agent}</span>
  </header>
  <div class="feed" bind:this={feed}>
    {#each messages as message (message.id)}
      {#if message.author === 'owner'}
        <ChatMessage name="You" avatar={null} time={time(message.at)} datetime={new Date(message.at).toISOString()}>{message.body}</ChatMessage>
      {:else}
        <ChatMessage name={agent?.name ?? message.author} avatar={agent?.logo ?? null} time={time(message.at)} datetime={new Date(message.at).toISOString()}>
          {message.body}
        </ChatMessage>
      {/if}
    {/each}
  </div>
  <div class="compose">
    <ChatInput
      placeholder="Message {agent?.name ?? 'the agent'}"
      agents={choices}
      agent={conversation.agent}
      busy={waiting}
      onsend={send}
    />
  </div>
{:else}
  <section class="missing">
    <h1 class="title">Conversation not found</h1>
    <a href="/">Back to Home</a>
  </section>
{/if}

<style>
  .head {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-4);
    height: var(--head-h);
    padding: 0 var(--space-7);
    border-bottom: 1px solid var(--bg3);
  }

  .title {
    overflow: hidden;
    color: var(--fg-bright);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .who {
    margin-left: auto;
    color: var(--grey);
    font-size: var(--text-small);
  }

  .feed {
    flex: 1;
    min-height: 0;
    padding: var(--space-5) var(--space-7);
    overflow-y: auto;
  }

  .compose {
    flex: none;
    padding: var(--space-5) var(--space-7) calc(var(--space-5) + var(--pwa-safe-bottom, 0px));
  }

  .missing {
    display: grid;
    flex: 1;
    place-content: center;
    gap: var(--space-4);
    text-align: center;
  }

  .missing a {
    color: var(--purple);
  }
</style>
