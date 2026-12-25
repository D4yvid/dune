<script lang="ts">
import '../styles/markdown.css';
import { workspace } from '../adapters/index.ts';
import Button from '../components/Button.svelte';
import Icon from '../components/Icon.svelte';
import PaneHeader from '../components/PaneHeader.svelte';
import NotFound from '../shell/NotFound.svelte';
import { liveWorkspace } from './live.svelte.ts';
import { renderMarkdown } from './markdown.ts';

let { projectId, docId }: { projectId: string; docId: string } = $props();

const live = liveWorkspace();

const doc = $derived(workspace.docs(projectId).find((d) => d.id === docId) ?? null);
const html = $derived(doc ? renderMarkdown(doc.markdown) : '');
const approval = $derived.by(() => {
  void live.revision;

  return doc?.approval ? workspace.approvalState(doc.approval) : null;
});
</script>

{#if doc}
  <PaneHeader icon={doc.icon} title={doc.title} meta="doc" />
  <div class="body">
    <!-- Sanitized by renderMarkdown (DOMPurify): the only {@html} in the app. -->
    <article class="markdown">{@html html}</article>
  </div>
  {#if approval}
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
