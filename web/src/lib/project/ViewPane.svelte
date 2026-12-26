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
  <div class="stage">
    <iframe class="frame" title={view.title} sandbox="allow-scripts" srcdoc={view.html}></iframe>
    <!--
      A touch inside the frame never reaches the app, so a swipe from the screen's edge would be
      the browser's own back. These strips keep the edges in the app, for its back gesture.
    -->
    <div class="edge left" aria-hidden="true"></div>
    <div class="edge right" aria-hidden="true"></div>
  </div>
{:else}
  <NotFound
    title="View not found"
    href="/p/{projectId}"
    label="Back to {workspace.project(projectId)?.name ?? 'the project'}"
  />
{/if}

<style>
  .stage {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .edge {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 20px;
  }

  .left {
    left: 0;
  }

  .right {
    right: 0;
  }

  .frame {
    flex: 1;
    width: 100%;
    min-height: 0;
    border: 0;
    background: var(--bg0);
  }
</style>
