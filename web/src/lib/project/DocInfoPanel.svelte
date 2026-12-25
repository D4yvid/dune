<script lang="ts">
import { workspace } from '../adapters/index.ts';
import Avatar from '../components/Avatar.svelte';
import Icon from '../components/Icon.svelte';
import SectionHeader from '../components/SectionHeader.svelte';
import { agentById } from '../home/agents.ts';
import { teamTone } from './team-tone.ts';

let {
  projectId,
  docId,
  rev,
}: { projectId: string; docId: string /** The revision open in the doc, if any. */; rev?: string } =
  $props();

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
    who,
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

{#snippet person(name: string)}
  <span class="person"
    ><Avatar {name} src={data.who(name).picture} size={18} /><span data-hue={data.who(name).hue} class="name"
      >{name}</span
    ></span
  >
{/snippet}

<section class="info" aria-label="Document">
  <SectionHeader>DOCUMENT</SectionHeader>
  <dl class="stats">
    {#if data.created}
      <div class="stat">
        <dt><Icon name="clock" />Created</dt>
        <dd>{when(data.created.at)}{@render person(data.created.agent)}</dd>
      </div>
    {/if}
    {#if data.edited}
      <div class="stat">
        <dt><Icon name="pencil" />Last edited</dt>
        <dd>{when(data.edited.at)}{@render person(data.edited.agent)}</dd>
      </div>
    {/if}
    <div class="stat">
      <dt><Icon name="users" />Editors</dt>
      <dd>{#each data.editors as name (name)}{@render person(name)}{:else}none{/each}</dd>
    </div>
    <div class="stat">
      <dt><Icon name="git-branch" />Commits</dt>
      <dd>{data.history.length}</dd>
    </div>
    <div class="stat">
      <dt><Icon name="file-text" />Size</dt>
      <dd>{data.words} words · {data.lines} lines</dd>
    </div>
  </dl>

  <SectionHeader>HISTORY</SectionHeader>
  <ol class="timeline">
    {#each data.history as commit, i (commit.sha)}
      <li class="commit">
        <span class={['node', { head: i === 0 }]} data-hue={commit.who.hue} aria-hidden="true"></span>
        <a class="body" href="/p/{projectId}/d/{docId}?rev={commit.sha}" aria-current={rev === commit.sha ? 'page' : undefined}>
          <p class="line">
            <span class="who" data-hue={commit.who.hue}>{commit.agent}</span>
            <code class="sha">{commit.sha}</code>
            <span class="diff"><span class="added">+{commit.added}</span> <span class="removed">−{commit.removed}</span></span>
          </p>
          <p class="message">{commit.message}</p>
          <p class="meta">
            <time datetime={new Date(commit.at).toISOString()}>{when(commit.at)}</time> · {commit.engine}
          </p>
        </a>
      </li>
    {:else}
      <li class="none">No commits yet.</li>
    {/each}
  </ol>
</section>

<style>
  .info {
    padding-bottom: var(--space-6);
  }

  .stats {
    display: grid;
    gap: var(--space-4);
    margin: 0;
    padding: var(--space-2) var(--space-6) var(--space-4);
  }

  .stat {
    display: grid;
    gap: var(--space-1);
  }

  dt {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--grey);
    font-size: var(--text);
  }

  dd {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-4);
    margin: 0 0 0 calc(18px + var(--icon-gap));
    color: var(--fg);
  }

  .person {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
  }

  .name {
    color: var(--hue, var(--fg-bright));
  }

  /* A git-log style line: each commit a square node on one rail, newest on top. */
  .timeline {
    margin: 0;
    padding: var(--space-2) var(--space-6) 0;
    list-style: none;
  }

  .commit {
    position: relative;
    display: flex;
    gap: var(--space-5);
    padding-bottom: var(--space-5);
  }

  .commit:not(:last-child)::before {
    content: '';
    position: absolute;
    top: 14px;
    bottom: 0;
    left: 5px;
    width: 2px;
    background: var(--bg3);
  }

  .node {
    flex: none;
    width: 12px;
    height: 12px;
    margin-top: 4px;
    border: 2px solid var(--hue, var(--grey));
    background: var(--bg-dim);
  }

  .node.head {
    background: var(--hue, var(--grey));
  }

  .body {
    display: grid;
    flex: 1;
    gap: var(--space-1);
    min-width: 0;
    margin: calc(-1 * var(--space-2)) 0;
    padding: var(--space-2) var(--space-3);
    color: inherit;
    text-decoration: none;
  }

  .body:hover {
    background: var(--bg1);
  }

  .body[aria-current='page'] {
    background: var(--bg-purple);
  }

  .line {
    display: flex;
    align-items: baseline;
    gap: var(--space-4);
    white-space: nowrap;
  }

  .who {
    color: var(--hue, var(--fg-bright));
  }

  .sha {
    color: var(--grey);
    font: inherit;
    font-size: var(--text);
  }

  .diff {
    margin-left: auto;
    font-size: var(--text);
  }

  .added {
    color: var(--green);
  }

  .removed {
    color: var(--red);
  }

  .message {
    overflow: hidden;
    color: var(--fg);
    font-size: var(--text);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    color: var(--grey-dim);
    font-size: var(--text);
  }

  .none {
    color: var(--grey-dim);
  }
</style>
