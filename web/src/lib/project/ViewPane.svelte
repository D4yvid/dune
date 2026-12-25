<script lang="ts">
import { workspace } from '../adapters/index.ts';
import PaneHeader from '../components/PaneHeader.svelte';
import NotFound from '../shell/NotFound.svelte';

let { projectId, viewId }: { projectId: string; viewId: string } = $props();

const view = $derived(workspace.views(projectId).find((v) => v.id === viewId) ?? null);
</script>

{#if view}
  <PaneHeader icon={view.icon} title={view.title} meta="view" />
  <!-- Agent-made pages run their scripts, but never as this origin: no allow-same-origin, no URL. -->
  <iframe class="frame" title={view.title} sandbox="allow-scripts" srcdoc={view.html}></iframe>
{:else}
  <NotFound
    title="View not found"
    href="/p/{projectId}"
    label="Back to {workspace.project(projectId)?.name ?? 'the project'}"
  />
{/if}

<style>
  .frame {
    flex: 1;
    width: 100%;
    min-height: 0;
    border: 0;
    background: var(--bg0);
  }
</style>
