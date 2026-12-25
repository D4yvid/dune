<script lang="ts">
import { LinkPreview } from 'bits-ui';
import type { Snippet } from 'svelte';
import type { Agent } from '../proto/Agent.ts';
import Avatar from './Avatar.svelte';

let {
  agent,
  open = $bindable(false),
  children,
}: { agent: Agent; open?: boolean; children: Snippet } = $props();

// Hover cards ignore touch, so on touch screens a tap toggles the card instead.
function ontap() {
  if (window.matchMedia('(pointer: coarse)').matches) open = !open;
}
</script>

<LinkPreview.Root bind:open openDelay={300} closeDelay={100}>
  <LinkPreview.Trigger>
    {#snippet child({ props })}
      <!-- A real button, so keyboards reach it and open the card too (bits-ui opens on visible focus). -->
      <button {...props} type="button" class="trigger" onclick={ontap} aria-label="{agent.name}, {agent.role}">
        {@render children()}
      </button>
    {/snippet}
  </LinkPreview.Trigger>
  <LinkPreview.Portal>
    <LinkPreview.Content side="right" sideOffset={8} collisionPadding={8}>
      {#snippet child({ props, wrapperProps, open: shown })}
        {#if shown}
          <div {...wrapperProps}>
            <div {...props} class="card">
              <div class="top">
                <Avatar name={agent.name} src={agent.picture} size={48} />
                <div>
                  <p class="name">{agent.name}</p>
                  <p class="role">{agent.role} · {agent.engine} · {agent.model}</p>
                </div>
              </div>
              <p class="row">doing: <b>{agent.activity ?? 'idle'}</b></p>
              {#if agent.machine}<p class="row">on: <b>{agent.machine}</b></p>{/if}
              <p class="row">memory: <b>{agent.memory_lessons} lessons</b></p>
            </div>
          </div>
        {/if}
      {/snippet}
    </LinkPreview.Content>
  </LinkPreview.Portal>
</LinkPreview.Root>

<style>
  .trigger {
    display: inline-flex;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .card {
    width: 240px;
    padding: var(--space-5);
    border: 1px solid var(--bg3);
    border-left: var(--accent-w) solid var(--purple);
    background: var(--bg-dim);
  }

  .top {
    display: flex;
    align-items: center;
    gap: var(--space-5);
  }

  .name {
    color: var(--fg-bright);
  }

  .role,
  .row {
    color: var(--grey);
    font-size: var(--text-small);
  }

  .row {
    margin-top: var(--space-3);
  }

  .row b {
    color: var(--fg);
    font-weight: normal;
  }
</style>
