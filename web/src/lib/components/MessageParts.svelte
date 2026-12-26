<script lang="ts">
import type { Snippet } from 'svelte';
import type { Agent } from '../proto/Agent.ts';
import type { MessagePart } from '../proto/MessagePart.ts';
import type { ChannelLink } from './channel-links.ts';
import { formatDirective } from './directives.ts';
import { type Mentionable, tokenOf } from './mentionables.ts';
import RichText from './RichText.svelte';
import ToolLine from './ToolLine.svelte';

type Approval = Extract<MessagePart, { kind: 'approval' }>;

let {
  parts,
  agents,
  channels = [],
  mentionables = [],
  approval,
}: {
  parts: MessagePart[];
  agents: Agent[];
  /** Channels a #title in the text links to. */
  channels?: ChannelLink[];
  /** What a token in the text (`@work:CLUB-28`, `@file:…`, a bare CLUB-28) cites. */
  mentionables?: Mentionable[];
  approval?: Snippet<[Approval]>;
} = $props();

/** The agents a mention part names, as mentionables, so their directives become chips. */
const all = $derived<Mentionable[]>([
  ...mentionables,
  ...agents
    .filter((a) => !mentionables.some((m) => m.kind === 'agent' && m.label === a.name))
    .map(
      (a): Mentionable => ({
        kind: 'agent',
        id: a.name,
        label: a.name,
        hints: { name: a.name },
        icon: 'robot',
        picture: a.picture,
      }),
    ),
]);
/** A mention part names an agent by id (or, from a typed `@Name`, by name): its directive. */
const agentDirective = (ref: string) => {
  const m = all.find((x) => x.kind === 'agent' && (x.id === ref || x.label === ref));

  return m ? tokenOf(m) : formatDirective('agent', { name: ref });
};
/** The message's words as markdown: text as written, a mention part as its directive. */
const line = $derived(
  parts
    .map((part) => {
      if (part.kind === 'text') return part.text;

      if (part.kind === 'mention') return agentDirective(part.agent);

      return part.kind === 'team_mention' ? `**@${part.team}**` : '';
    })
    .join(''),
);
</script>

<div class="parts">
  {#if line}<RichText text={line} mentionables={all} {channels} breaks />{/if}
  {#each parts as part, i (i)}
    {#if part.kind === 'tool_call'}
      <ToolLine name={part.name} summary={part.summary} status={part.status} />
    {:else if part.kind === 'approval' && approval}
      {@render approval(part)}
    {/if}
  {/each}
</div>

