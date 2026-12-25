<script lang="ts">
import { workItems, workspace } from '../adapters/index.ts';
import Avatar from '../components/Avatar.svelte';
import Icon from '../components/Icon.svelte';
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
    inbox: workspace.inbox(projectId),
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

<div class="overview">
  <header class="title">
    <Avatar name={data.project?.name ?? projectId} src={data.project?.icon ?? null} size={48} />
    <div>
      <h1>{data.project?.name ?? projectId}</h1>
      <p class="hint">Pick something on the left. Esc brings you back here.</p>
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
      <h2>Waiting on you</h2>
      {#each data.inbox as item (item.id)}
        <a class="row" href="{base}/c/{item.thread_id}"><Icon name="inbox" /><span class="text">{item.title}</span></a>
      {/each}
    </section>
  {/if}

  {#if data.working.length > 0}
    <section>
      <h2>Working now</h2>
      {#each data.working as agent (agent.name)}
        <a class="row" href={sessionHref(projectId, agent.name)}>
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

<style>
  .overview {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-7);
    width: 100%;
    max-width: 720px;
    min-height: 0;
    margin: 0 auto;
    padding: var(--space-8) var(--space-7);
    overflow-y: auto;
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--space-5);
  }

  h1 {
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

  dt {
    font-size: var(--text-small);
  }

  dd {
    margin: 0;
    color: var(--fg-bright);
  }

  h2 {
    margin-bottom: var(--space-3);
    font-size: var(--text-small);
    letter-spacing: 0.05em;
    text-transform: uppercase;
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
    background: var(--bg1);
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
