<script lang="ts">
import { workItems, workspace } from '../adapters/index.ts';
import Avatar from '../components/Avatar.svelte';
import InboxCard from '../components/InboxCard.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import { liveWorkspace } from './live.svelte.ts';
import { sessionHref } from './sessions.ts';
import StateGlyph from './work/StateGlyph.svelte';
import { ago } from './work/work-tone.ts';

/** The project with no view open: what needs the owner, who is working, and what moved lately. */
let { projectId }: { projectId: string } = $props();

const live = liveWorkspace();
const data = $derived.by(() => {
  void live.revision;
  const agents = workspace.agents(projectId);
  const items = workItems.list(projectId);

  return {
    project: workspace.project(projectId),
    inbox: workspace.inbox(projectId).map((item) => {
      const threads = workspace.threads(projectId);
      const thread = threads.find((t) => t.id === item.thread_id);
      const channel = threads.find((t) => t.id === thread?.parent);

      return { item, where: `#${[channel?.title, thread?.title].filter(Boolean).join(' › ')}` };
    }),
    working: agents.filter((a) => a.status === 'working' || a.status === 'waiting_owner'),
    agents: agents.length,
    open: items.filter((w) => w.state !== 'done').length,
    recent: items.toSorted((a, b) => b.updated_at - a.updated_at).slice(0, 5),
    channels: workspace.threads(projectId).filter((t) => t.parent === null && t.kind !== 'direct')
      .length,
  };
});
const base = $derived(`/p/${projectId}`);
</script>

<PaneHeader icon="inbox" title="Inbox" meta={data.project?.name ?? projectId} />
<div class="overview">
<div class="inner">
  <header class="title">
    <Avatar name={data.project?.name ?? projectId} src={data.project?.icon ?? null} size={48} />
    <div>
      <p class="project-name">{data.project?.name ?? projectId}</p>
      <p class="hint">Pick something on the left; Esc brings you back here.</p>
    </div>
  </header>

  <dl class="stats">
    <div><dt>Waiting on you</dt><dd>{data.inbox.length}</dd></div>
    <div><dt>Agents working</dt><dd>{data.working.length}/{data.agents}</dd></div>
    <div><dt>Open work items</dt><dd>{data.open}</dd></div>
    <div><dt>Channels</dt><dd>{data.channels}</dd></div>
  </dl>

  {#if data.inbox.length > 0}
    <section>
      <h2>Needs your attention</h2>
      <div class="cards">
        {#each data.inbox as { item, where } (item.id)}
          <InboxCard kind={item.kind} title={item.title} summary={item.summary} href="{base}/c/{item.thread_id}" {where} />
        {/each}
      </div>
    </section>
  {/if}

  {#if data.working.length > 0}
    <section>
      <h2>Working now</h2>
      {#each data.working as agent (agent.name)}
        <a class="row" href={sessionHref(projectId, agent.name)} data-agent-hover={agent.name}>
          <Avatar name={agent.name} src={agent.picture} size={18} />
          <span class="text">{agent.name}</span>
          <span class="dim">{agent.activity ?? agent.role}</span>
        </a>
      {/each}
    </section>
  {/if}

  {#if data.recent.length > 0}
    <section>
      <h2>Recently moved</h2>
      {#each data.recent as item (item.id)}
        <a class="row" href="{base}/w/{item.id}">
          <StateGlyph state={item.state} />
          <span class="dim">{item.id}</span>
          <span class="text">{item.title}</span>
          <span class="dim when">{ago(item.updated_at)}</span>
        </a>
      {/each}
    </section>
  {/if}
</div>
</div>

<style>
  /* Centred both ways; auto margins, not centring, so a tall overview still scrolls from its top. */
  .overview {
    display: flex;
    flex: 1;
    min-height: 0;
    padding: calc(2 * var(--space-7)) var(--space-7);
    overflow-x: hidden;
    overflow-y: auto;
  }

  /* min-width 0: a long title ellipsizes inside instead of widening the column past the screen. */
  .inner {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-7);
    width: 100%;
    max-width: 800px;
    margin: auto;
  }

  .cards {
    display: grid;
    gap: var(--space-4);
  }

  /* Inside the card the inbox cards take its whole width. */
  .cards :global(> a.card) {
    max-width: none;
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--space-5);
  }

  .project-name {
    color: var(--fg-bright);
  }

  .hint,
  dt,
  h2,
  .dim {
    color: var(--grey);
  }

  .stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: var(--space-4);
    margin: 0;
  }

  .stats div {
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }


  dd {
    margin: 0;
    color: var(--fg-bright);
  }

  /* Each list is a card of its own; the whole overview keeps the one body size. */
  section {
    padding: var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  h2 {
    margin-bottom: var(--space-4);
    font-size: var(--text);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: 32px;
    padding: 0 var(--space-3);
    color: var(--fg);
    text-decoration: none;
  }

  .row:hover {
    background: var(--bg2);
    color: var(--fg-bright);
  }

  .text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .when {
    margin-left: auto;
    flex: none;
  }
</style>
