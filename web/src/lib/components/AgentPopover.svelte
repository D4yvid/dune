<script lang="ts">
import { Popover } from 'bits-ui';
import type { Snippet } from 'svelte';
import type { Agent } from '../proto/Agent.ts';
import AgentProfile, { type TailStep } from './AgentProfile.svelte';

/**
 * An agent's profile card in a popover. Wraps a trigger (its picture), or, with `near` and no
 * children, opens beside any element: a mention chip, a name in a list.
 */
let {
  agent,
  open = $bindable(false),
  near,
  sessionHref,
  tail = [],
  children,
}: {
  agent: Agent;
  open?: boolean;
  near?: HTMLElement;
  sessionHref?: string;
  tail?: TailStep[];
  children?: Snippet;
} = $props();
</script>

<Popover.Root bind:open>
  {#if children}
    <Popover.Trigger class="agent-trigger" aria-label="{agent.name}, {agent.role}">{@render children()}</Popover.Trigger>
  {/if}
  <Popover.Portal>
    <Popover.Content
      class="agent-popover"
      side="right"
      align="start"
      sideOffset={8}
      collisionPadding={8}
      customAnchor={near ?? null}
    >
      <AgentProfile {agent} {sessionHref} {tail} />
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>

<style>
  :global(.agent-trigger) {
    display: inline-flex;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  :global(.agent-popover) {
    z-index: 50;
    width: 320px;
    padding: var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }
</style>
