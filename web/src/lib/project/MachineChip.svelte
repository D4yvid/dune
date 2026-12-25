<script lang="ts">
import { workspace } from '../adapters/index.ts';
import Icon from '../components/Icon.svelte';

/** Another machine by name: a link to its doc, or red when no doc declares it. */
let { projectId, name }: { projectId: string; name: string } = $props();

const target = $derived(workspace.stateMachines(projectId).find((m) => m.name === name));
</script>

{#if target}
  <a class="chip link" href="/p/{projectId}/d/{target.docId}"><Icon name="algorithm" />{name}</a>
{:else}
  <span class="chip missing"><Icon name="algorithm" />{name}</span>
{/if}

<style>
  .link:hover {
    border-color: var(--purple);
    color: var(--fg-bright);
  }

  .missing {
    border-color: var(--red);
    color: var(--red);
  }
</style>
