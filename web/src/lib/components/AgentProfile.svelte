<script lang="ts" module>
import type { IconName } from '../icons/paths.ts';
import type { ToolStatus } from '../proto/ToolStatus.ts';

/** One of the last entries of an agent's session: a tool call, or a line it wrote, thought or was told. */
export type TailStep =
  | { kind: 'tool'; name: string; summary: string; status: ToolStatus }
  | { kind: 'note'; icon: IconName; text: string };
</script>

<script lang="ts">
import type { Agent } from '../proto/Agent.ts';
import type { AgentStatus } from '../proto/AgentStatus.ts';
import Avatar from './Avatar.svelte';
import Button from './Button.svelte';
import Icon from './Icon.svelte';
import ToolLine from './ToolLine.svelte';
import { plainDirectives } from './directives.ts';

let {
  agent,
  sessionHref,
  tail = [],
}: {
  agent: Agent;
  /** The agent's live session, where the owner watches and steers it. */
  sessionHref?: string;
  /** The last entries of its session, oldest first: a `tail -3` of its transcript. */
  tail?: TailStep[];
} = $props();

const STATUS: Record<AgentStatus, { label: string; tone: string; icon: IconName }> = {
  working: { label: 'Working on', tone: 'var(--green)', icon: 'play' },
  waiting_owner: { label: 'Waiting on you', tone: 'var(--yellow)', icon: 'clock' },
  error: { label: 'Stopped with an error', tone: 'var(--red)', icon: 'zap' },
  idle: { label: 'Idle', tone: 'var(--grey)', icon: 'clock' },
};
const status = $derived(STATUS[agent.status]);
</script>

<div class="card">
  <div class="top">
    <Avatar name={agent.name} src={agent.picture} size={48} status={agent.status} />
    <div class="who">
      <p class="name">{agent.name}</p>
      <p class="dim">{agent.role}</p>
    </div>
  </div>

  <p class="doing" style:--tone={status.tone}>
    <Icon name={status.icon} /><span>{status.label}{#if agent.activity && agent.status === 'working'}{' '}<b
          >{agent.activity}</b
        >{/if}</span>
  </p>

  <ul class="facts">
    <li><Icon name="cpu" /><span>{agent.engine} · {agent.model}</span></li>
    {#if agent.machine}<li><Icon name="server" /><span>{agent.machine}</span></li>{/if}
    <li><Icon name="notebook" /><span>{agent.memory_lessons} lessons</span></li>
  </ul>

  {#if tail.length > 0}
    <div class="tail">
      <p class="label">Latest</p>
      {#each tail as step, i (i)}
        {#if step.kind === 'tool'}
          <ToolLine name={step.name} summary={step.summary} status={step.status} size="default" oneLine />
        {:else}
          <p class="note"><Icon name={step.icon} /><span>{plainDirectives(step.text)}</span></p>
        {/if}
      {/each}
    </div>
  {/if}

  {#if sessionHref}
    <Button variant="primary" href={sessionHref}><Icon name="message" />Open session</Button>
  {/if}
</div>

<style>
  /* The card keeps the app's one body size, 16.5px, icons and all. */
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    font-size: var(--text);
  }

  .card :global(.btn) {
    justify-content: center;
    font-size: var(--text);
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

  .dim,
  .label {
    color: var(--grey);
  }

  .doing {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--tone);
  }

  .doing b {
    color: var(--fg);
    font-weight: normal;
  }

  .facts {
    display: grid;
    gap: var(--space-2);
    margin: 0;
    padding: var(--space-4) 0 0;
    border-top: 1px solid var(--bg3);
    list-style: none;
  }

  .facts li,
  .note {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-width: 0;
  }

  .facts li :global(.icon),
  .note :global(.icon) {
    flex: none;
    color: var(--grey);
  }

  /* One column no wider than the card, so long lines cut instead of pushing out of it. */
  .tail {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-2);
    padding-top: var(--space-4);
    border-top: 1px solid var(--bg3);
  }

  .tail :global(.tool) {
    margin-top: 0;
  }

  .note span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
