<script lang="ts">
import { type Snippet, tick } from 'svelte';
import { goto } from '$app/navigation';
import { workspace } from '../adapters/index.ts';
import type { Agent } from '../proto/Agent.ts';
import AgentHoverCard from '../components/AgentHoverCard.svelte';
import ApprovalCard from '../components/ApprovalCard.svelte';
import ChatMessage from '../components/ChatMessage.svelte';
import Icon from '../components/Icon.svelte';
import MentionComposer from '../components/MentionComposer.svelte';
import MessageParts from '../components/MessageParts.svelte';
import SeenLine from '../components/SeenLine.svelte';
import NotFound from '../shell/NotFound.svelte';
import { viewport } from '../shell/viewport.svelte.ts';
import { liveWorkspace } from './live.svelte.ts';

let { projectId, threadId }: { projectId: string; threadId: string } = $props();

const live = liveWorkspace();
let feed = $state<HTMLElement | null>(null);
let composer = $state<MentionComposer | null>(null);

const data = $derived.by(() => {
  void live.revision;
  const threads = workspace.threads(projectId);
  const thread = threads.find((t) => t.id === threadId) ?? null;
  const messages = workspace.messages(threadId);
  const agents = workspace.agents(projectId);
  const channel = thread?.parent ? (threads.find((t) => t.id === thread.parent) ?? null) : thread;

  return {
    project: workspace.project(projectId),
    thread,
    channel,
    agents,
    feed: messages.map((message) => ({
      message,
      agent: agents.find((a) => a.name === message.author),
    })),
    approved: new Set(
      messages.filter((m) => workspace.approvalState(m.id) === 'approved').map((m) => m.id),
    ),
  };
});
const title = $derived(
  data.thread?.parent
    ? `${data.channel?.title ?? ''} › ${data.thread.title}`
    : (data.thread?.title ?? ''),
);

const time = (at: number) =>
  new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });

// Scroll only the feed: scrollIntoView would also scroll the sliding panel's ancestors.
$effect(() => {
  void data.feed.length;
  void tick().then(() => {
    if (feed) feed.scrollTop = feed.scrollHeight;
  });
});
</script>

{#snippet card(agent: Agent | undefined, picture: Snippet)}
  {#if agent}
    <AgentHoverCard {agent}>{@render picture()}</AgentHoverCard>
  {:else}
    {@render picture()}
  {/if}
{/snippet}

{#if data.thread}
  <header class="head">
    <Icon name="hash" />
    <h1 class="title">{title}</h1>
    <span class="meta">{data.thread.parent ? 'thread' : 'channel'} · {data.thread.participants.length} members · live</span>
    {#if viewport.narrow}
      <a class="people" href="/p/{projectId}/people" aria-label="Team and machines"><Icon name="users" /></a>
    {/if}
  </header>
  <div class="feed" bind:this={feed}>
    {#each data.feed as { message, agent } (message.id)}
      <ChatMessage
        name={message.author === 'owner' ? 'You' : message.author}
        avatar={agent?.picture ?? null}
        status={agent?.status}
        time={time(message.at)}
        datetime={new Date(message.at).toISOString()}
      >
        {#snippet hover(picture)}
          {@render card(agent, picture)}
        {/snippet}
        <MessageParts parts={message.parts} agents={data.agents}>
          {#snippet approval(part)}
            <ApprovalCard
              title={part.title}
              summary={part.summary}
              state={data.approved.has(message.id) ? 'approved' : 'pending'}
              onapprove={() => workspace.approve(message.id)}
              onopen={part.doc ? () => goto(`/p/${projectId}/d/${part.doc}`) : undefined}
              oncomment={() => composer?.focus(`Re: ${part.title} — `)}
            />
          {/snippet}
        </MessageParts>
      </ChatMessage>
      <SeenLine names={message.seen_by} />
    {/each}
  </div>
  <div class="compose">
    <MentionComposer
      bind:this={composer}
      agents={data.agents}
      placeholder="Message # {data.channel?.title ?? data.thread.title} · @mention to steer"
      onsend={(parts) => workspace.post(threadId, parts)}
    />
  </div>
{:else}
  <NotFound title="Channel not found" href="/p/{projectId}" label="Back to {data.project?.name ?? 'the project'}" />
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
    background: var(--bg-dim);
    color: var(--grey);
  }

  .title {
    overflow: hidden;
    color: var(--fg-bright);
    font-size: inherit;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    overflow: hidden;
    font-size: var(--text-small);
    white-space: nowrap;
  }

  .people {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    margin-left: auto;
    color: var(--grey);
  }

  .feed {
    display: grid;
    flex: 1;
    align-content: start;
    gap: var(--space-4);
    min-height: 0;
    padding: var(--space-6) var(--space-7);
    overflow-y: auto;
  }

  .compose {
    flex: none;
    padding: var(--space-4) var(--space-7) calc(var(--space-6) + var(--pwa-safe-bottom, 0px));
  }
</style>
