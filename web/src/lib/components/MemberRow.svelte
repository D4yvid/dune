<script lang="ts">
import type { Snippet } from 'svelte';
import type { Agent } from '../proto/Agent.ts';
import Avatar from './Avatar.svelte';
import type { Hue } from './hue.ts';
import Icon from './Icon.svelte';

let {
  agent,
  tone,
  hover,
}: {
  agent: Agent;
  /** The team hue, for the name. */
  tone?: Hue;
  hover?: Snippet<[Snippet]>;
} = $props();
</script>

{#snippet picture()}
  <Avatar name={agent.name} src={agent.picture} size={28} status={agent.status} />
{/snippet}

<div class="row">
  {#if hover}{@render hover(picture)}{:else}{@render picture()}{/if}
  <div class="text">
    <span class="name" data-hue={tone} data-agent-card={agent.name}>{agent.name}</span>
    <span class="status">
      <span>{agent.activity ?? 'idle'}</span>
      {#if agent.machine}<span class="machine"><Icon name="server" /> {agent.machine}</span>{/if}
    </span>
  </div>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-2) var(--space-6);
  }

  .row:hover {
    background: var(--bg1);
  }

  .text {
    display: grid;
    min-width: 0;
  }

  .name {
    color: var(--hue, var(--fg-bright));
    cursor: pointer;
    line-height: 1.15;
  }

  .status {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    overflow: hidden;
    color: var(--grey);
    font-size: var(--text-small);
    white-space: nowrap;
  }

  .machine {
    display: inline-flex;
    align-items: center;
    gap: var(--icon-gap);
  }
</style>
