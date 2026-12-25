<script lang="ts">
import { Popover } from 'bits-ui';
import type { Snippet } from 'svelte';
import type { Agent } from '../proto/Agent.ts';
import type { AgentStatus } from '../proto/AgentStatus.ts';
import Avatar from './Avatar.svelte';
import Button from './Button.svelte';
import Icon from './Icon.svelte';

let {
  agent,
  open = $bindable(false),
  sessionHref,
  now,
  children,
}: {
  agent: Agent;
  open?: boolean;
  /** The agent's live session, where the owner watches and steers it. */
  sessionHref?: string;
  /** The latest step of its session, in a line. */
  now?: string;
  children: Snippet;
} = $props();

const STATUS: Record<AgentStatus, { label: string; tone: string }> = {
  working: { label: 'Working', tone: 'var(--green)' },
  waiting_owner: { label: 'Waiting on you', tone: 'var(--yellow)' },
  error: { label: 'Error', tone: 'var(--red)' },
  idle: { label: 'Idle', tone: 'var(--grey)' },
};
const status = $derived(STATUS[agent.status]);
</script>

<Popover.Root bind:open>
  <Popover.Trigger class="agent-trigger" aria-label="{agent.name}, {agent.role}">{@render children()}</Popover.Trigger>
  <Popover.Portal>
    <Popover.Content class="agent-popover" side="right" align="start" sideOffset={8} collisionPadding={8}>
      <div class="top">
        <Avatar name={agent.name} src={agent.picture} size={48} status={agent.status} />
        <div class="who">
          <p class="name">{agent.name}</p>
          <p class="role">{agent.role}</p>
        </div>
      </div>
      <p class="status" style:--tone={status.tone}>
        <span class="sq"></span>{status.label}{#if agent.activity} · <b>{agent.activity}</b>{/if}
      </p>
      <dl class="facts">
        <dt>Engine</dt>
        <dd>{agent.engine} · {agent.model}</dd>
        {#if agent.machine}<dt>Machine</dt>
          <dd>{agent.machine}</dd>{/if}
        <dt>Memory</dt>
        <dd>{agent.memory_lessons} lessons</dd>
      </dl>
      {#if now}
        <p class="label">Now</p>
        <p class="now">{now}</p>
      {/if}
      {#if sessionHref}
        <Button variant="primary" href={sessionHref}><Icon name="message" />Open session</Button>
      {/if}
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
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    width: 260px;
    padding: var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  :global(.agent-popover .btn) {
    justify-content: center;
  }

  .top {
    display: flex;
    align-items: center;
    gap: var(--space-5);
  }

  .who {
    min-width: 0;
  }

  .name {
    color: var(--fg-bright);
  }

  .role,
  .facts,
  .label {
    color: var(--grey);
    font-size: var(--text-small);
  }

  .status {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    font-size: var(--text-small);
    color: var(--tone);
  }

  .status b {
    color: var(--fg);
    font-weight: normal;
  }

  .sq {
    width: 6px;
    height: 6px;
    flex: none;
    background: var(--tone);
  }

  .facts {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-2) var(--space-5);
    margin: 0;
    padding-top: var(--space-4);
    border-top: 1px solid var(--bg3);
  }

  .facts dd {
    margin: 0;
    color: var(--fg);
  }

  .label {
    padding-top: var(--space-4);
    border-top: 1px solid var(--bg3);
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }

  .now {
    margin-top: calc(-1 * var(--space-2));
    overflow-wrap: anywhere;
    font-size: var(--text-small);
  }
</style>
