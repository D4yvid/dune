<script lang="ts">
import { onMount, tick } from 'svelte';
import { conversations } from '#lib/adapters/index.ts';
import Composer from '#lib/components/Composer.svelte';
import ChatMessage from '#lib/components/ChatMessage.svelte';
import RichText from '#lib/components/RichText.svelte';
import { agentById } from '#lib/home/agents.ts';
import NotFound from '#lib/shell/NotFound.svelte';

let { id }: { id: string } = $props();

let revision = $state(0);

/** The same author again within a minute joins the message before. */
const follows = (
  prev: { author: string; at: number } | undefined,
  next: { author: string; at: number },
) => !!prev && prev.author === next.author && next.at - prev.at < 60_000;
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
    <span class="who">orchestrator · on {agent?.name ?? conversation.agent}</span>
  </header>
  <div class="feed" bind:this={feed}>
    {#each messages as message, i (message.id)}
      <ChatMessage
        name={message.author === 'owner' ? 'You' : 'Orchestrator'}
        avatar={message.author === 'owner' ? null : (agent?.logo ?? null)}
        time={time(message.at)}
        datetime={new Date(message.at).toISOString()}
        continued={follows(messages[i - 1], message)}><RichText text={message.body} breaks /></ChatMessage
      >
    {/each}
  </div>
  <div class="compose">
    <Composer chat placeholder="Message the orchestrator" busy={waiting} onsend={(body) => send(body)} />
  </div>
{:else}
  <NotFound title="Conversation not found" href="/" label="Back to Home" />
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
</style>
