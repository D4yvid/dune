<script lang="ts">
import '../../styles/markdown.css';
import { workItems, workspace } from '../../adapters/index.ts';
import Icon from '../../components/Icon.svelte';
import PaneHeader from '../../components/PaneHeader.svelte';
import NotFound from '../../shell/NotFound.svelte';
import { renderMarkdown } from '../markdown.ts';
import PriorityGlyph from './PriorityGlyph.svelte';
import StateGlyph from './StateGlyph.svelte';
import WorkActivityFeed from './WorkActivityFeed.svelte';
import { workVersion } from './work-live.svelte.ts';
import { STATE_LABEL } from './work-tone.ts';

/** One work item open, as in Linear: title, description, then its activity and discussion. */
let { projectId, itemId }: { projectId: string; itemId: string } = $props();

const version = workVersion();
const items = $derived.by(() => {
  void version.value;

  return workItems.list(projectId);
});
const index = $derived(items.findIndex((w) => w.id === itemId));
const item = $derived(items[index]);
const description = $derived(workItems.description(itemId));
const activity = $derived.by(() => {
  void version.value;

  return workItems.activity(itemId);
});
const hrefOf = (id: string | undefined) => (id ? `/p/${projectId}/w/${id}` : undefined);
const prev = $derived(hrefOf(items[index - 1]?.id));
const next = $derived(hrefOf(items[index + 1]?.id));
</script>

{#if item}
  <PaneHeader icon="git-pull-request" title="{item.id} {item.title}">
    {#snippet trailing()}
      <span class="nav">
        <a class="back" href="/p/{projectId}/t/work-items">Work items</a>
        <span class="pos">{index + 1} / {items.length}</span>
        <a class="step" href={prev} aria-label="Previous item" aria-disabled={!prev}><Icon name="chevron-up" /></a>
        <a class="step" href={next} aria-label="Next item" aria-disabled={!next}><Icon name="chevron-down" /></a>
      </span>
    {/snippet}
  </PaneHeader>
  <div class="body">
    <article class="item">
      <p class="facts"><StateGlyph state={item.state} /> {STATE_LABEL[item.state]} · <PriorityGlyph priority={item.priority} /> · {item.id}</p>
      <h2 class="title">{item.title}</h2>
      {#if description}
        <!-- Sanitized by renderMarkdown (DOMPurify). -->
        <div class="markdown">{@html renderMarkdown(description)}</div>
      {:else}
        <p class="empty">No description yet.</p>
      {/if}
      <hr />
      <WorkActivityFeed
        {activity}
        agents={workspace.agents(projectId)}
        oncomment={(body, replyTo) => workItems.comment(itemId, body, replyTo)}
        onreact={(commentId, reaction) => workItems.react(commentId, reaction)}
      />
    </article>
  </div>
{:else}
  <NotFound title="Work item not found" href="/p/{projectId}/t/work-items" label="Back to the work items" />
{/if}

<style>
  .nav {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    color: var(--grey);
  }

  .back {
    margin-right: var(--space-4);
    color: var(--grey);
    text-decoration: none;
  }

  .back:hover,
  .step:hover {
    color: var(--fg-bright);
  }

  .step {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    color: var(--fg);
  }

  .step[aria-disabled='true'] {
    color: var(--grey-dim);
    pointer-events: none;
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-7) var(--space-7) calc(var(--space-7) * 3);
  }

  .item {
    max-width: 760px;
    margin: 0 auto;
  }

  .facts {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: 0 0 var(--space-4);
    color: var(--grey);
  }

  .title {
    margin: 0 0 var(--space-6);
    color: var(--fg-bright);
    font-size: inherit;
    font-weight: bold;
  }

  .empty {
    color: var(--grey-dim);
  }

  hr {
    margin: var(--space-7) 0;
    border: 0;
    border-top: 1px solid var(--bg3);
  }
</style>
