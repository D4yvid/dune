<script lang="ts">
import { onMount, tick } from 'svelte';
import { agentSessions, workspace } from '../adapters/index.ts';
import type { SessionStep } from '../adapters/agent-sessions.ts';
import Avatar from '../components/Avatar.svelte';
import Composer from '../components/Composer.svelte';
import NotFound from '../shell/NotFound.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import RichText from '../components/RichText.svelte';
import ToolLine from '../components/ToolLine.svelte';
import { liveWorkspace } from './live.svelte.ts';
import { projectMentionables } from './mentionables.ts';

let { projectId, name }: { projectId: string; name: string } = $props();

const live = liveWorkspace();
let revision = $state(0);
let feed = $state<HTMLElement>();

onMount(() => agentSessions.subscribe(() => revision++));

const agent = $derived.by(() => {
  void live.revision;

  return workspace.agents(projectId).find((a) => a.name === name);
});
const steps = $derived.by((): SessionStep[] => {
  void revision;

  return agent ? agentSessions.steps(agent) : [];
});
const mentionables = $derived(projectMentionables(projectId));
const STATUS = {
  working: 'working',
  waiting_owner: 'waiting on you',
  error: 'error',
  idle: 'idle',
} as const;
const time = (at: number) =>
  new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
const pictureOf = (who: string) =>
  workspace.agents(projectId).find((a) => a.name === who)?.picture ?? null;

$effect(() => {
  void steps.length;
  void tick().then(() => {
    if (feed) feed.scrollTop = feed.scrollHeight;
  });
});
</script>

{#if agent}
  <PaneHeader icon="robot" title="{agent.name} · session" meta="{agent.role} · {STATUS[agent.status]}">
    {#snippet face()}<Avatar name={agent.name} src={agent.picture} size={18} />{/snippet}
  </PaneHeader>
  <div class="feed" bind:this={feed}>
    {#each steps as step, i (i)}
      {#if step.kind === 'prompt'}
        <div class="prompt">
          <p class="from">
            <Avatar name={step.who === 'owner' ? 'You' : step.who} src={pictureOf(step.who)} size={18} />
            <span>{step.who === 'owner' ? 'You' : step.who}</span>
            <time datetime={new Date(step.at).toISOString()}>{time(step.at)}</time>
          </p>
          <RichText text={step.text} {mentionables} />
        </div>
      {:else if step.kind === 'thinking'}
        <div class="thinking"><p class="label">Thinking</p><RichText text={step.text} {mentionables} /></div>
      {:else if step.kind === 'text'}
        <div class="said"><RichText text={step.text} {mentionables} /></div>
      {:else}
        <div class="call">
          <ToolLine name={step.name} summary={step.summary} status={step.status} />
          {#if step.output}<pre class="output">{step.output}</pre>{/if}
        </div>
      {/if}
    {/each}
    {#if agent.status === 'working'}
      <p class="working"><span class="pulse"></span>{agent.activity ?? 'working'}</p>
    {/if}
  </div>
  <div class="compose">
    <Composer
      chat
      {mentionables}
      placeholder="Message {agent.name} · steer this session"
      onsend={(text) => agentSessions.send(agent, text)}
    />
  </div>
{:else}
  <NotFound title="Agent not found" href="/p/{projectId}" label="Back to the project" />
{/if}

<style>
  .feed {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-5);
    min-height: 0;
    padding: var(--space-6) var(--space-7);
    overflow-y: auto;
  }

  .prompt {
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  .from {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    margin-bottom: var(--space-3);
    color: var(--fg-bright);
  }

  .from time {
    color: var(--grey);
    font-size: var(--text-small);
  }

  .thinking {
    padding-left: var(--space-5);
    border-left: 1px solid var(--bg3);
    color: var(--grey);
  }

  .label {
    font-size: var(--text-small);
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }

  .call :global(.tool) {
    margin-top: 0;
  }

  .output {
    max-height: 7lh;
    margin: 0;
    padding: var(--space-3) var(--space-5);
    overflow: auto;
    border: 1px solid var(--bg2);
    border-top: 0;
    color: var(--grey);
    font: inherit;
    font-size: var(--text-small);
    white-space: pre-wrap;
  }

  .working {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--yellow);
  }

  .pulse {
    width: 6px;
    height: 6px;
    background: var(--yellow);
    animation: pulse 1s steps(2, jump-none) infinite;
  }

  @keyframes pulse {
    to {
      opacity: 0.2;
    }
  }

  .compose {
    flex: none;
    padding: var(--space-4) var(--space-7) calc(var(--space-6) + var(--pwa-safe-bottom, 0px));
  }
</style>
