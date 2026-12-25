<script lang="ts">
import { workspace } from '../adapters/index.ts';
import PaneHeader from '../components/PaneHeader.svelte';
import InboxCard from '../components/InboxCard.svelte';
import { liveWorkspace } from './live.svelte.ts';

/** A project's inbox, or, without one, every project's (Home). */
let { projectId }: { projectId?: string } = $props();

const live = liveWorkspace();

const items = $derived.by(() => {
  void live.revision;

  return workspace.inbox(projectId).map((item) => {
    const thread = workspace.threads(item.project_id).find((t) => t.id === item.thread_id);
    const channel = workspace.threads(item.project_id).find((t) => t.id === thread?.parent);
    const path = [channel?.title, thread?.title].filter(Boolean).join(' › ');

    const project = workspace.project(item.project_id)?.name ?? item.project_id;

    return { item, where: projectId ? `#${path}` : `#${path} · ${project}` };
  });
});
</script>

<PaneHeader
  icon="inbox"
  title="Inbox"
  meta={projectId ? `${items.length} pending` : `${items.length} pending · across all projects`}
/>
<div class="list">
  {#each items as { item, where } (item.id)}
    <InboxCard
      kind={item.kind}
      title={item.title}
      summary={item.summary}
      href="/p/{item.project_id}/c/{item.thread_id}"
      {where}
    />
  {:else}
    <p class="empty">Nothing needs you right now.</p>
  {/each}
</div>

<style>
  .list {
    display: grid;
    flex: 1;
    align-content: start;
    gap: var(--space-4);
    min-height: 0;
    padding: var(--space-6) var(--space-7);
    overflow-y: auto;
  }

  .empty {
    color: var(--grey-dim);
  }
</style>
