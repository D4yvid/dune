<script lang="ts">
import { workspace } from '../adapters/index.ts';
import Avatar from '../components/Avatar.svelte';
import SectionHeader from '../components/SectionHeader.svelte';
import { agentById } from '../home/agents.ts';
import { teamTone } from './team-tone.ts';

let { projectId, docId }: { projectId: string; docId: string } = $props();

const data = $derived.by(() => {
  const doc = workspace.docs(projectId).find((d) => d.id === docId);
  const history = workspace.docHistory(docId);
  const agents = workspace.agents(projectId);
  const hues = Object.fromEntries(workspace.teams(projectId).map((t) => [t.id, teamTone(t.icon)]));
  const who = (name: string) => {
    const agent = agents.find((a) => a.name === name);

    return { name, picture: agent?.picture ?? null, hue: agent ? hues[agent.team_id] : undefined };
  };

  const text = doc?.markdown ?? '';

  return {
    history: history.map((c) => ({
      ...c,
      who: who(c.agent),
      engine: agentById(c.engine)?.name ?? c.engine,
    })),
    created: history.at(-1),
    edited: history[0],
    editors: [...new Set(history.map((c) => c.agent))],
    words: text.split(/\s+/).filter(Boolean).length,
    lines: text.split('\n').length,
  };
});

const when = (at: number) =>
  new Date(at).toLocaleString([], {
    day: '2-digit',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  });
</script>

<section class="info" aria-label="Document">
  <SectionHeader>DOCUMENT</SectionHeader>
  <dl class="stats side-card">
    {#if data.created}
      <dt>created</dt>
      <dd>{when(data.created.at)} · {data.created.agent}</dd>
    {/if}
    {#if data.edited}
      <dt>edited</dt>
      <dd>{when(data.edited.at)} · {data.edited.agent}</dd>
    {/if}
    <dt>commits</dt>
    <dd>{data.history.length}</dd>
    <dt>editors</dt>
    <dd>{data.editors.join(', ') || 'none'}</dd>
    <dt>size</dt>
    <dd>{data.words} words · {data.lines} lines</dd>
  </dl>

  <SectionHeader>HISTORY</SectionHeader>
  {#each data.history as commit (commit.sha)}
    <article class="commit side-card">
      <header class="head">
        <Avatar name={commit.who.name} src={commit.who.picture} size={18} />
        <span class="who" data-hue={commit.who.hue}>{commit.agent}</span>
        <span class="engine">· {commit.engine}</span>
        <time class="time" datetime={new Date(commit.at).toISOString()}>{when(commit.at)}</time>
      </header>
      <p class="message">{commit.message}</p>
      <p class="meta">
        <code class="sha">{commit.sha}</code>
        <span class="added">+{commit.added}</span>
        <span class="removed">−{commit.removed}</span>
      </p>
    </article>
  {:else}
    <p class="none">No commits yet.</p>
  {/each}
</section>

<style>
  .info {
    padding-bottom: var(--space-6);
  }

  .stats {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-2) var(--space-4);
    margin-top: 0;
    font-size: var(--text-small);
  }

  dt {
    color: var(--grey-dim);
  }

  dd {
    margin: 0;
    color: var(--fg);
  }

  .commit {
    display: grid;
    gap: var(--space-2);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-width: 0;
    font-size: var(--text-small);
    white-space: nowrap;
  }

  .who {
    color: var(--hue, var(--fg-bright));
  }

  .engine {
    overflow: hidden;
    color: var(--grey-dim);
    text-overflow: ellipsis;
  }

  .time {
    margin-left: auto;
    color: var(--grey-dim);
  }

  .message {
    color: var(--fg);
  }

  .meta {
    display: flex;
    gap: var(--space-4);
    font-size: var(--text-small);
  }

  .sha {
    color: var(--grey);
    font: inherit;
  }

  .added {
    color: var(--green);
  }

  .removed {
    color: var(--red);
  }

  .none {
    padding: var(--space-2) var(--space-6);
    color: var(--grey-dim);
  }
</style>
