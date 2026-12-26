<script lang="ts">
import { workspace } from '../adapters/index.ts';
import AgentPopover from '../components/AgentPopover.svelte';
import type { Agent } from '../proto/Agent.ts';
import { parseDirectives } from '../components/directives.ts';
import { linkMentions, type Mentionable } from '../components/mentionables.ts';
import { projectMentionables } from './mentionables.ts';
import PreviewPopover from './previews/PreviewPopover.svelte';
import { sessionHref, sessionTail } from './sessions.ts';

/**
 * One agent card for the whole project: a click on any agent's mention chip (its `data-token`) or
 * on anything marked `data-agent-card="Tony"` (a name in a list) opens it beside what was clicked;
 * a second's rest on any of those, or on `data-agent-hover="Tony"` (a link to the agent), opens it
 * without taking the click. Any other mention chip shows a preview of what it cites after that
 * second: a symbol's code, a channel's last messages, a state machine's states.
 */
let { projectId }: { projectId: string } = $props();

let shown = $state<{ agent: Agent; anchor: HTMLElement } | null>(null);
/** Any other chip's preview: a symbol's code, a channel's last messages, a machine's states. */
let preview = $state<{ mention: Mentionable; anchor: HTMLElement } | null>(null);
let previewOpen = $state(false);

/** What a chip that is not an agent cites; a #channel chip goes by its title. */
function mentionOf(el: HTMLElement): Mentionable | undefined {
  const token = el.dataset.token;

  if (!token) return undefined;

  const all = projectMentionables(projectId);
  const [first] = linkMentions(token, all);

  if (first && 'mention' in first) return first.mention;

  const title = /^\{!@channel\(name: "(.*)"\)!\}$/.exec(token)?.[1];

  return title ? all.find((m) => m.kind === 'channel' && m.label === title) : undefined;
}
let open = $state(false);

/** The agent a chip (`{!@agent(id: "ag_tony", name: "Tony")!}`, a typed `@Tony`) or a marked element names, by its name now. */
const nameOf = (el: HTMLElement) => {
  const token = el.dataset.token ?? '';
  const [only] = parseDirectives(token);
  const isAgent = only && 'directive' in only && only.directive.name === 'agent';
  const directive = isAgent ? mentionOf(el)?.label : undefined;

  const typed = token.startsWith('@') && !token.includes(':') ? token.slice(1) : undefined;

  return (
    el.dataset.agentHover ??
    el.dataset.agentCard ??
    (directive === undefined ? typed : String(directive))
  );
};

/** What resting on `el` opens: an agent's card, any other chip's preview, or nothing. */
function cardFor(el: HTMLElement): (() => void) | undefined {
  const name = nameOf(el);
  const agent = name ? workspace.agents(projectId).find((a) => a.name === name) : undefined;

  if (agent)
    return () => {
      shown = { agent, anchor: el };
      open = true;
    };

  const mention = mentionOf(el);

  return mention && !mention.missing
    ? () => {
        preview = { mention, anchor: el };
        previewOpen = true;
      }
    : undefined;
}

const AGENT = '[data-agent-hover], [data-agent-card], [data-token]';
const CHIP_DELAY = 500;
const ROW_DELAY = 1000;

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

  // Resting the pointer on any agent (a chip, a row, a link) for a second opens its card too;
  // on any other chip, its preview.
  let timer: ReturnType<typeof setTimeout> | undefined;
  let resting: HTMLElement | null = null;
  const onover = (event: MouseEvent) => {
    const el = event.target instanceof Element ? event.target.closest<HTMLElement>(AGENT) : null;

    // Moving between the parts of the same row keeps the second already counting.
    if (el === resting) return;

    resting = el;
    clearTimeout(timer);
    const show = el ? cardFor(el) : undefined;

    // A chip opens at the tooltip's half second (it shows in place of its tooltip); rows take a second.
    if (el && show) timer = setTimeout(show, el.dataset.token ? CHIP_DELAY : ROW_DELAY);
  };

  document.addEventListener('click', onclick);
  document.addEventListener('mouseover', onover);
  // Chips show their card or preview instead of a tooltip while this host is here.
  document.body.dataset.chipPreviews = '';

  return () => {
    clearTimeout(timer);
    document.removeEventListener('click', onclick);
    document.removeEventListener('mouseover', onover);
    delete document.body.dataset.chipPreviews;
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

{#if preview}
  {#key preview}
    <PreviewPopover bind:open={previewOpen} {projectId} mention={preview.mention} near={preview.anchor} />
  {/key}
{/if}
