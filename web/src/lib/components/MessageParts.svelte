<script lang="ts">
import type { Snippet } from 'svelte';
import type { Agent } from '../proto/Agent.ts';
import type { MessagePart } from '../proto/MessagePart.ts';
import type { ChannelLink } from './channel-links.ts';
import { formatDirective } from './directives.ts';
import type { Mentionable } from './mentionables.ts';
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
    .filter((a) => !mentionables.some((m) => m.kind === 'agent' && m.id === a.name))
    .map(
      (a): Mentionable => ({
        kind: 'agent',
        id: a.name,
        label: a.name,
        icon: 'robot',
        picture: a.picture,
      }),
    ),
]);
/** The message's words as markdown: text as written, a mention part as its directive. */
const line = $derived(
  parts
    .map((part) => {
      if (part.kind === 'text') return part.text;

      if (part.kind === 'mention') return formatDirective('agent', { name: part.agent });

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

