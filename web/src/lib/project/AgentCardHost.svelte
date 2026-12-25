<script lang="ts">
import { workspace } from '../adapters/index.ts';
import AgentPopover from '../components/AgentPopover.svelte';
import type { Agent } from '../proto/Agent.ts';
import { sessionHref, sessionTail } from './sessions.ts';

/**
 * One agent card for the whole project: a click on any agent's mention chip (`data-token="@Tony"`) or
 * on anything marked `data-agent-card="Tony"` (a name in a list) opens it beside what was clicked;
 * a second's rest on `data-agent-hover="Tony"` (a link to the agent) opens it without taking the click.
 */
let { projectId }: { projectId: string } = $props();

let shown = $state<{ agent: Agent; anchor: HTMLElement } | null>(null);
let open = $state(false);

const nameOf = (el: HTMLElement) => {
  const token = el.dataset.token;

  return (
    el.dataset.agentCard ??
    (token?.startsWith('@') && !token.includes(':') ? token.slice(1) : undefined)
  );
};

$effect(() => {
  const onclick = (event: MouseEvent) => {
    const el =
      event.target instanceof Element
        ? event.target.closest<HTMLElement>('[data-agent-card], [data-token]')
        : null;

    const name = el ? nameOf(el) : undefined;
    const agent = name ? workspace.agents(projectId).find((a) => a.name === name) : undefined;

    if (!el || !agent) return;

    event.preventDefault();
    shown = { agent, anchor: el };
    // After this click settles, or the popover takes the very click that opened it for one outside.
    setTimeout(() => {
      open = true;
    });
  };

  // Resting the pointer on an agent marked `data-agent-hover` for a second opens its card too.
  let timer: ReturnType<typeof setTimeout> | undefined;
  let resting: HTMLElement | null = null;
  const onover = (event: MouseEvent) => {
    const el =
      event.target instanceof Element
        ? event.target.closest<HTMLElement>('[data-agent-hover]')
        : null;

    const agent = el
      ? workspace.agents(projectId).find((a) => a.name === el.dataset.agentHover)
      : undefined;

    // Moving between the parts of the same row keeps the second already counting.
    if (el === resting) return;

    resting = el;
    clearTimeout(timer);

    if (!el || !agent) return;

    timer = setTimeout(() => {
      shown = { agent, anchor: el };
      open = true;
    }, 1000);
  };

  document.addEventListener('click', onclick);
  document.addEventListener('mouseover', onover);

  return () => {
    clearTimeout(timer);
    document.removeEventListener('click', onclick);
    document.removeEventListener('mouseover', onover);
  };
});
</script>

{#if shown}
  {#key shown}
    <AgentPopover
      bind:open
      agent={shown.agent}
      near={shown.anchor}
      sessionHref={sessionHref(projectId, shown.agent.name)}
      tail={sessionTail(shown.agent)}
    />
  {/key}
{/if}
