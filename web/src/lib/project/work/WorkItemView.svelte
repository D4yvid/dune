<script lang="ts">
import '../../styles/markdown.css';
import { goto } from '$app/navigation';
import { onMount } from 'svelte';
import { workItems, workspace } from '../../adapters/index.ts';
import Icon from '../../components/Icon.svelte';
import PaneHeader from '../../components/PaneHeader.svelte';
import NotFound from '../../shell/NotFound.svelte';
import { renderMarkdown } from '../markdown.ts';
import { linkMentionsHtml } from '../mention-html.ts';
import { projectMentionables } from '../mentionables.ts';
import PriorityGlyph from './PriorityGlyph.svelte';
import StateGlyph from './StateGlyph.svelte';
import WorkActivityFeed from './WorkActivityFeed.svelte';
import { workHistory } from './work-history.svelte.ts';
import { workVersion } from './work-live.svelte.ts';
import { STATE_LABEL } from './work-tone.ts';

/** One work item open, as in Linear: title, description, then its activity and discussion. */
let { projectId, itemId }: { projectId: string; itemId: string } = $props();

const version = workVersion();
const items = $derived.by(() => {
  void version.value;

  return workItems.list(projectId);
});
const item = $derived(items.find((w) => w.id === itemId));
const mentionables = $derived.by(() => {
  void version.value;

  return projectMentionables(projectId);
});
const description = $derived(workItems.description(itemId));
const activity = $derived.by(() => {
  void version.value;

  return workItems.activity(itemId);
});
onMount(() => workHistory.visit(itemId));

const step = (by: -1 | 1) => {
  const id = workHistory.step(by);

  if (id) void goto(`/p/${projectId}/w/${id}`);
};
</script>

{#if item}
  <PaneHeader icon="git-pull-request" title="{item.id} {item.title}">
    {#snippet leading()}
      <a class="back" href="/p/{projectId}/t/work-items" aria-label="Back to the work items" title="Work items"
        ><Icon name="chevron-left" /></a
      >
    {/snippet}
    {#snippet trailing()}
      <span class="nav">
        <button type="button" class="step" aria-label="Back" title={workHistory.back} disabled={!workHistory.back} onclick={() => step(-1)}
          ><Icon name="chevron-left" /></button
        >
        <button
          type="button"
          class="step"
          aria-label="Forward"
          title={workHistory.forward}
          disabled={!workHistory.forward}
          onclick={() => step(1)}><Icon name="chevron-right" /></button
        >
      </span>
    {/snippet}
  </PaneHeader>
  <div class="body">
    <article class="item">
      <p class="facts"><StateGlyph state={item.state} /> {STATE_LABEL[item.state]} · <PriorityGlyph priority={item.priority} /> · {item.id}</p>
      <h2 class="title">{item.title}</h2>
      {#if description}
        <!-- Sanitized by renderMarkdown (DOMPurify). -->
        <div class="markdown">{@html linkMentionsHtml(renderMarkdown(description), mentionables)}</div>
      {:else}
        <p class="empty">No description yet.</p>
      {/if}
      <hr />
      <WorkActivityFeed
        {activity}
        {mentionables}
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
    gap: var(--space-2);
  }

  .back {
    display: grid;
    flex: none;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 1px solid var(--bg3);
    color: var(--fg);
  }

  .back:hover {
    border-color: var(--purple);
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .step {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg);
    cursor: pointer;
  }

  .step:hover:not(:disabled) {
    background: var(--bg1);
    color: var(--fg-bright);
  }

  .step:disabled {
    color: var(--grey-dim);
    cursor: default;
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
