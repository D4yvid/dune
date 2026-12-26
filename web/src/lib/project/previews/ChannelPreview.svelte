<script lang="ts">
import { goto } from '$app/navigation';
import { workspace } from '../../adapters/index.ts';
import ChatMessage from '../../components/ChatMessage.svelte';
import MessageParts from '../../components/MessageParts.svelte';
import type { Mentionable } from '../../components/mentionables.ts';
import type { Message } from '../../proto/Message.ts';
import { projectMentionables } from '../mentionables.ts';
import { teamTone } from '../team-tone.ts';

/** A channel's last three messages, drawn as the chat draws them, smaller. */
let { projectId, mention }: { projectId: string; mention: Mentionable } = $props();

const LAST = 3;

const data = $derived.by(() => {
  const threads = workspace.threads(projectId);
  const thread = threads.find((t) => t.id === mention.id || t.title === mention.id);
  const all = thread ? workspace.messages(thread.id) : [];
  const messages = all.slice(-LAST);
  const agents = workspace.agents(projectId);
  const same = (a: Message | undefined, b: Message) =>
    !!a && a.author === b.author && b.at - a.at < 60_000;

  return {
    href: thread ? `/p/${projectId}/c/${thread.id}` : null,
    agents,
    feed: messages.map((message, i) => ({
      message,
      agent: agents.find((a) => a.name === message.author),
      continued: same(messages[i - 1], message),
    })),
    hues: Object.fromEntries(workspace.teams(projectId).map((t) => [t.id, teamTone(t.icon)])),
  };
});

const mentionables = $derived(projectMentionables(projectId));
/** A click anywhere on a message opens the channel on it. */
const open = (id: string) => {
  if (data.href) void goto(`${data.href}?message=${encodeURIComponent(id)}`);
};

const time = (at: number) =>
  new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
</script>

<div class="feed">
  {#each data.feed as { message, agent, continued } (message.id)}
    <div
      class="jump"
      role="link"
      tabindex="0"
      aria-label="Open this message in the channel"
      onclick={() => open(message.id)}
      onkeydown={(event) => event.key === 'Enter' && open(message.id)}
    >
    <ChatMessage
      small
      {continued}
      name={message.author === 'owner' ? 'You' : message.author}
      avatar={agent?.picture ?? null}
      status={agent?.status}
      tone={agent ? data.hues[agent.team_id] : undefined}
      time={time(message.at)}
      datetime={new Date(message.at).toISOString()}
    >
      <MessageParts parts={message.parts} agents={data.agents} {mentionables} />
    </ChatMessage>
    </div>
  {:else}
    <p class="none">No messages yet.</p>
  {/each}
</div>

<style>
  .feed {
    /* The card's own padding is the rows' edge: their hover stays inside it. */
    --message-pad: var(--space-5);

    display: grid;
    max-height: 320px;
    overflow: hidden;
  }

  .jump:first-child > :global(.message) {
    margin-top: 0;
  }

  .jump {
    cursor: pointer;
  }

  /* The whole message is the link: its chips are text here, with no card or link of their own. */
  .jump :global(.mention-ref),
  .jump :global(.mention) {
    pointer-events: none;
  }

  .none {
    margin: 0;
    color: var(--grey);
  }
</style>
