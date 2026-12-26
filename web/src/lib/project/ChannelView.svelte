<script lang="ts">
import type { Message } from '../proto/Message.ts';
import { type Snippet, tick } from 'svelte';
import { goto } from '$app/navigation';
import { workspace } from '../adapters/index.ts';
import type { Agent } from '../proto/Agent.ts';
import AgentPopover from '../components/AgentPopover.svelte';
import ApprovalCard from '../components/ApprovalCard.svelte';
import ChatMessage from '../components/ChatMessage.svelte';
import Composer from '../components/Composer.svelte';
import { toParts } from '../components/mentions.ts';
import MessageParts from '../components/MessageParts.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import SeenLine from '../components/SeenLine.svelte';
import NotFound from '../shell/NotFound.svelte';
import { sessionHref, sessionTail } from './sessions.ts';
import { liveWorkspace } from './live.svelte.ts';
import { projectMentionables } from './mentionables.ts';
import { teamTone } from './team-tone.ts';

let {
  projectId,
  threadId,
  focus = null,
}: {
  projectId: string;
  threadId: string;
  /** A message to open on (from a preview): centred in the feed and marked. */
  focus?: string | null;
} = $props();

const mentionables = $derived(projectMentionables(projectId));

const live = liveWorkspace();
let feed = $state<HTMLElement | null>(null);
let composer = $state<Composer | null>(null);
/** A click on a message's author puts a mention of them in the composer, as Discord does. */
const mentionAgent = (name: string) => {
  const m = mentionables.find((x) => x.kind === 'agent' && x.label === name);

  if (m) composer?.mention(m);
};

/** Discord-style groups: the same author again within a minute joins the message before. */
const follows = (prev: Message | undefined, next: Message | undefined) =>
  !!prev && !!next && prev.author === next.author && next.at - prev.at < 60_000;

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
    feed: messages.map((message, i) => ({
      message,
      agent: agents.find((a) => a.name === message.author),
      continued: follows(messages[i - 1], message),
      last: !follows(message, messages[i + 1]),
    })),
    channels: threads
      .filter((t) => t.kind !== 'direct')
      .map((t) => ({ title: t.title, href: `/p/${projectId}/c/${t.id}` })),
    hues: Object.fromEntries(workspace.teams(projectId).map((t) => [t.id, teamTone(t.icon)])),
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

/** The project's Chat: a direct thread with the orchestrator. */
const chat = $derived(data.thread?.kind === 'direct');
const orchestrator = $derived(data.thread?.participants[0] ?? 'the orchestrator');
const meta = $derived.by(() => {
  if (!data.thread) return '';

  if (chat) return `chat with ${orchestrator} · orchestrator`;

  return `${data.thread.parent ? 'thread' : 'channel'} · ${data.thread.participants.length} members · live`;
});

const time = (at: number) =>
  new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });

const centre = (box: HTMLElement, el: HTMLElement) => {
  const offset = el.getBoundingClientRect().top - box.getBoundingClientRect().top;

  box.scrollTop += Math.round(offset - (box.clientHeight - el.offsetHeight) / 2);
};

// Scroll only the feed: scrollIntoView would also scroll the sliding panel's ancestors.
const count = $derived(data.feed.length);

// Only a new message scrolls: approvals re-read the workspace but must not move the reader.
$effect(() => {
  void count;
  void focus;
  void tick().then(() => {
    const target = focus
      ? feed?.querySelector<HTMLElement>(`[data-message="${CSS.escape(focus)}"]`)
      : null;

    if (feed && target) centre(feed, target);
    else if (feed) feed.scrollTop = feed.scrollHeight;
  });
});
</script>

{#snippet card(agent: Agent | undefined, picture: Snippet)}
  {#if agent}
    <AgentPopover {agent} sessionHref={sessionHref(projectId, agent.name)} tail={sessionTail(agent)}>{@render picture()}</AgentPopover>
  {:else}
    {@render picture()}
  {/if}
{/snippet}

{#if data.thread}
  <PaneHeader icon={chat ? 'message' : 'hash'} {title} {meta} />
  <div class="feed" bind:this={feed}>
    {#each data.feed as { message, agent, continued, last } (message.id)}
      <ChatMessage
        {continued}
        id={message.id}
        marked={message.id === focus}
        name={message.author === 'owner' ? 'You' : message.author}
        avatar={agent?.picture ?? null}
        status={agent?.status}
        tone={agent ? data.hues[agent.team_id] : undefined}
        time={time(message.at)}
        datetime={new Date(message.at).toISOString()}
        onname={agent ? () => mentionAgent(agent.name) : undefined}
      >
        {#snippet hover(picture)}
          {@render card(agent, picture)}
        {/snippet}
        <MessageParts parts={message.parts} agents={data.agents} channels={data.channels} {mentionables}>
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
      {#if last}<SeenLine names={message.seen_by} />{/if}
    {/each}
  </div>
  <div class="compose">
    <Composer
      chat
      bind:this={composer}
      {mentionables}
      placeholder={chat
        ? `Message ${orchestrator} · @mention to steer`
        : `Message # ${data.channel?.title ?? data.thread.title} · @mention to steer`}
      onsend={(text) => workspace.post(threadId, toParts(text, data.agents))}
    />
  </div>
{:else}
  <NotFound title="Channel not found" href="/p/{projectId}" label="Back to {data.project?.name ?? 'the project'}" />
{/if}

<style>

  .feed {
    display: grid;
    flex: 1;
    align-content: start;
    min-height: 0;
    padding: var(--space-2) var(--space-7) var(--space-6);
    overflow-y: auto;
    --message-pad: var(--space-7);
  }

  .compose {
    flex: none;
    padding: var(--space-4) var(--space-7) calc(var(--space-6) + var(--pwa-safe-bottom, 0px));
  }
</style>
