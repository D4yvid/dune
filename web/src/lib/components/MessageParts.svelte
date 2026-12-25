<script lang="ts">
import type { Snippet } from 'svelte';
import type { Agent } from '../proto/Agent.ts';
import type { MessagePart } from '../proto/MessagePart.ts';
import { type ChannelLink, linkChannels } from './channel-links.ts';
import Mention from './Mention.svelte';
import { type RefLink, linkRefs } from './ref-links.ts';
import ToolLine from './ToolLine.svelte';

type Approval = Extract<MessagePart, { kind: 'approval' }>;

let {
  parts,
  agents,
  channels = [],
  refs = [],
  approval,
}: {
  parts: MessagePart[];
  agents: Agent[];
  /** Channels a #title in the text links to. */
  channels?: ChannelLink[];
  /** Work items an id in the text (CLUB-28) links to. */
  refs?: RefLink[];
  approval?: Snippet<[Approval]>;
} = $props();

const picture = (name: string) => agents.find((a) => a.name === name)?.picture ?? null;
</script>

<div class="parts">
  <p class="line">
    {#each parts as part, i (i)}
      {#if part.kind === 'text'}{#each linkChannels(part.text, channels) as segment, j (j)}{#if 'channel' in segment}<Mention
              agent={segment.channel.title}
              icon="hash"
              href={segment.channel.href}
            />{:else}{#each linkRefs(segment.text, refs) as piece, k (k)}{#if 'ref' in piece}<Mention
                  agent={piece.ref.id}
                  icon="git-pull-request"
                  href={piece.ref.href}
                />{:else}<span class="t">{piece.text}</span>{/if}{/each}{/if}{/each}{:else if part.kind === 'mention'}<Mention
          agent={part.agent}
          src={picture(part.agent)}
        />{:else if part.kind === 'team_mention'}<span class="team">{part.team}</span>{/if}
    {/each}
  </p>
  {#each parts as part, i (i)}
    {#if part.kind === 'tool_call'}
      <ToolLine name={part.name} summary={part.summary} status={part.status} />
    {:else if part.kind === 'approval' && approval}
      {@render approval(part)}
    {/if}
  {/each}
</div>

<style>
  /* Only the message's own text keeps its line breaks: template whitespace collapses. */
  .line {
    overflow-wrap: anywhere;
  }

  .t {
    white-space: pre-wrap;
  }

  .team {
    padding: 0 var(--space-2);
    border: 1px solid var(--border-mention);
    background: var(--bg-purple);
    color: var(--fg-bright);
  }
</style>
