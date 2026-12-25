<script lang="ts">
import '../styles/markdown.css';
import { workspace } from '../adapters/index.ts';
import Button from '../components/Button.svelte';
import Icon from '../components/Icon.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import NotFound from '../shell/NotFound.svelte';
import { lineDiff } from '../diff/line-diff.ts';
import LogbookFilters from './LogbookFilters.svelte';
import LogbookView from './LogbookView.svelte';
import type { LogFilter } from './logbook.ts';
import { liveWorkspace } from './live.svelte.ts';
import { renderMarkdown } from './markdown.ts';

let {
  projectId,
  docId,
  rev,
}: {
  projectId: string;
  docId: string /** A commit sha: show the doc as it left it. */;
  rev?: string;
} = $props();

const live = liveWorkspace();

const doc = $derived(workspace.docs(projectId).find((d) => d.id === docId) ?? null);
/** The chosen revision and the one before it, when a commit is open. */
const revision = $derived.by(() => {
  if (!rev) return null;

  const history = workspace.docHistory(docId);
  const index = history.findIndex((c) => c.sha === rev);
  const commit = history[index];

  return commit
    ? { commit, diff: lineDiff(history[index + 1]?.markdown ?? '', commit.markdown) }
    : null;
});
let mode = $state<'diff' | 'contents'>('diff');
let filter = $state<LogFilter>({ query: '', day: '', agent: '', kind: '' });
const SIGNS = { added: '+', removed: '−', same: ' ' } as const;
const html = $derived(doc ? renderMarkdown(revision?.commit.markdown ?? doc.markdown) : '');
const when = (at: number) =>
  new Date(at).toLocaleString([], {
    day: '2-digit',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  });
const approval = $derived.by(() => {
  void live.revision;

  return doc?.approval ? workspace.approvalState(doc.approval) : null;
});
</script>

{#if doc}
  <PaneHeader icon={doc.icon} title={doc.title} meta={revision ? `revision ${revision.commit.sha}` : undefined}>
    {#snippet trailing()}
      {#if doc.kind === 'logbook' && !revision}<LogbookFilters {projectId} markdown={doc.markdown} bind:filter />{/if}
      {#if doc.kind === 'machine'}<a class="diagram" href="/p/{projectId}/t/state-machines?m={doc.id.replace(/^machine-/, '')}"><Icon name="algorithm" /> Open the diagram</a>{/if}
    {/snippet}
  </PaneHeader>
  {#if revision}
    <div class="revision">
      <span class="what">
        <code>{revision.commit.sha}</code> · {revision.commit.agent} · {when(revision.commit.at)}
        <span class="message">{revision.commit.message}</span>
      </span>
      <span class="modes" role="group" aria-label="Show">
        <button type="button" aria-pressed={mode === 'diff'} onclick={() => (mode = 'diff')}>Diff</button>
        <button type="button" aria-pressed={mode === 'contents'} onclick={() => (mode = 'contents')}>Contents</button>
      </span>
      <a class="latest" href="/p/{projectId}/d/{docId}">Back to latest</a>
    </div>
  {/if}
  <div class="body">
    {#if revision && mode === 'diff'}
      <pre class="diff">{#each revision.diff as line, i (i)}<span class="row" data-kind={line.kind}
            ><span class="sign" aria-hidden="true">{SIGNS[line.kind]}</span
            >{line.text}
</span>{/each}</pre>
    {:else if doc.kind === 'logbook' && !revision}
      <LogbookView {projectId} markdown={doc.markdown} {filter} />
    {:else}
      <!-- Sanitized by renderMarkdown (DOMPurify): the only {@html} in the app. -->
      <article class="markdown">{@html html}</article>
    {/if}
  </div>
  {#if approval && !revision}
    <div class="bar" data-state={approval}>
      {#if approval === 'pending'}
        <span>This plan waits for your approval</span>
        <Button variant="primary" onclick={() => doc.approval && workspace.approve(doc.approval)}>Approve</Button>
      {:else}
        <span class="done"><Icon name="check" /> Approved</span>
      {/if}
    </div>
  {/if}
{:else}
  <NotFound
    title="Doc not found"
    href="/p/{projectId}"
    label="Back to {workspace.project(projectId)?.name ?? 'the project'}"
  />
{/if}

<style>
  .diagram {
    display: inline-flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--grey);
    text-decoration: none;
  }

  .diagram:hover {
    color: var(--fg-bright);
  }

  .body {
    flex: 1;
    min-height: 0;
    padding: var(--space-7);
    overflow-y: auto;
  }

  .markdown {
    max-width: 720px;
  }

  .revision {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3) var(--space-6);
    padding: var(--space-4) var(--space-7);
    border-bottom: 1px solid var(--bg3);
    background: var(--bg0);
  }

  .what {
    flex: 1;
    min-width: 0;
    color: var(--fg);
  }

  .what code {
    color: var(--purple);
    font: inherit;
  }

  .message {
    display: block;
    color: var(--grey);
  }

  .modes {
    display: flex;
  }

  .modes button {
    min-height: 32px;
    padding: 0 var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    color: var(--grey);
    font: inherit;
    cursor: pointer;
  }

  .modes button[aria-pressed='true'] {
    border-color: var(--purple);
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .latest {
    color: var(--purple);
  }

  .diff {
    margin: 0;
    font: inherit;
    white-space: pre-wrap;
  }

  .row {
    display: block;
    padding: 0 var(--space-3);
    color: var(--grey);
  }

  .row[data-kind='added'] {
    background: color-mix(in srgb, var(--green) 14%, transparent);
    color: var(--fg-bright);
  }

  .row[data-kind='removed'] {
    background: color-mix(in srgb, var(--red) 14%, transparent);
    color: var(--fg);
    text-decoration: line-through;
  }

  .sign {
    display: inline-block;
    width: 2ch;
    color: var(--grey-dim);
  }

  .bar {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-5);
    padding: var(--space-4) var(--space-7) calc(var(--space-4) + var(--pwa-safe-bottom, 0px));
    border-top: 1px solid var(--bg3);
    border-left: var(--accent-w) solid var(--yellow);
    background: var(--bg1);
    color: var(--fg);
  }

  .bar[data-state='approved'] {
    border-left-color: var(--green);
  }

  .done {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--green);
  }
</style>
