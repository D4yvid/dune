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
import MachineDocView from './MachineDocView.svelte';
import CodeView from './source/CodeView.svelte';
import type { LogFilter } from './logbook.ts';
import { liveWorkspace } from './live.svelte.ts';
import { renderMarkdown } from '../components/markdown.ts';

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
/** Preview renders the doc; Code shows its markdown as written. Only plain docs: the log book and machines have views of their own. */
let view = $state<'preview' | 'code'>('preview');
const machine = $derived(
  doc?.kind === 'machine'
    ? workspace.stateMachines(projectId).find((m) => m.docId === doc.id)
    : undefined,
);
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
      {#if doc.kind === 'logbook' && !revision && view === 'preview'}<LogbookFilters {projectId} markdown={doc.markdown} bind:filter />{/if}
      {#if !revision && !doc.kind}
        <span class="segmented" role="group" aria-label="Show the doc as">
          <button type="button" aria-pressed={view === 'preview'} onclick={() => (view = 'preview')}><Icon name="eye" /> Preview</button>
          <button type="button" aria-pressed={view === 'code'} onclick={() => (view = 'code')}><Icon name="code" /> Code</button>
        </span>
      {/if}
    {/snippet}
  </PaneHeader>
  {#if revision}
    <div class="revision">
      <span class="what">
        <code>{revision.commit.sha}</code> · {revision.commit.agent} · {when(revision.commit.at)}
        <span class="message">{revision.commit.message}</span>
      </span>
      <span class="segmented" role="group" aria-label="Show">
        <button type="button" aria-pressed={mode === 'diff'} onclick={() => (mode = 'diff')}>Diff</button>
        <button type="button" aria-pressed={mode === 'contents'} onclick={() => (mode = 'contents')}>Contents</button>
      </span>
      <a class="latest" href="/p/{projectId}/d/{docId}">Back to latest</a>
    </div>
  {/if}
  {#if view === 'code' && !revision && !doc.kind}
    <CodeView text={doc.markdown} path="{doc.id}.md" />
  {:else}
  <div class="body">
    {#if revision && mode === 'diff'}
      <pre class="diff">{#each revision.diff as line, i (i)}<span class="row" data-kind={line.kind}
            ><span class="sign" aria-hidden="true">{SIGNS[line.kind]}</span
            >{line.text}
</span>{/each}</pre>
    {:else if doc.kind === 'logbook' && !revision}
      <LogbookView {projectId} markdown={doc.markdown} {filter} />
    {:else if machine && !revision}
      <MachineDocView {projectId} {machine} />
    {:else}
      <!-- Sanitized by renderMarkdown (DOMPurify): the only {@html} in the app. -->
      <article class="markdown">{@html html}</article>
    {/if}
  </div>
  {/if}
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
