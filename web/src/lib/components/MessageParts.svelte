<script lang="ts">
import type { Snippet } from 'svelte';
import type { Agent } from '../proto/Agent.ts';
import type { MessagePart } from '../proto/MessagePart.ts';
import Mention from './Mention.svelte';
import ToolLine from './ToolLine.svelte';

type Approval = Extract<MessagePart, { kind: 'approval' }>;

let {
  parts,
  agents,
  approval,
}: { parts: MessagePart[]; agents: Agent[]; approval?: Snippet<[Approval]> } = $props();

const picture = (name: string) => agents.find((a) => a.name === name)?.picture ?? null;
</script>

<div class="parts">
  <p class="line">
    {#each parts as part, i (i)}
      {#if part.kind === 'text'}{part.text}{:else if part.kind === 'mention'}<Mention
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
  .line {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .line:empty {
    display: none;
  }

  .team {
    padding: 0 var(--space-2);
    border: 1px solid var(--border-mention);
    background: var(--bg-purple);
    color: var(--fg-bright);
  }
</style>
