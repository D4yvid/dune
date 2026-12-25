<script lang="ts">
import type { Snippet } from 'svelte';
import { workspace } from '../adapters/index.ts';
import NotFound from '../shell/NotFound.svelte';

let { projectId, children }: { projectId: string; children: Snippet } = $props();
</script>

<!-- Every project level checks its project first: an unknown id never renders data from elsewhere. -->
{#if workspace.project(projectId)}
  {@render children()}
{:else}
  <NotFound title="Project not found" href="/" label="Back to Home" />
{/if}
