<script lang="ts">
import { PRIORITY_LABEL } from './work-tone.ts';

/** Urgent is an orange square with a bang; high, medium and low are three pixel bars lit to their level; none is a dash row. */
let { priority }: { priority: number } = $props();

const lit = $derived(priority === 2 ? 3 : priority === 3 ? 2 : priority === 4 ? 1 : 0);
</script>

<span class="priority" role="img" aria-label={PRIORITY_LABEL[priority] ?? PRIORITY_LABEL[0]}>
  {#if priority === 1}
    <svg class="urgent" viewBox="0 0 14 14" width="14" height="14" shape-rendering="crispEdges" aria-hidden="true">
      <rect width="14" height="14" fill="var(--orange)" />
      <rect x="6" y="3" width="2" height="5" fill="var(--bg-dim)" />
      <rect x="6" y="10" width="2" height="2" fill="var(--bg-dim)" />
    </svg>
  {:else if priority === 0}
    <span class="none"><span></span><span></span><span></span></span>
  {:else}
    <span class="bars">
      {#each [1, 2, 3] as bar (bar)}<span class="bar" data-bar={bar} data-lit={bar <= lit}></span>{/each}
    </span>
  {/if}
</span>

<style>
  .priority {
    display: inline-grid;
    flex: none;
    place-items: center;
    width: 14px;
    height: 14px;
  }

  .urgent {
    display: block;
  }

  .bars {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 12px;
  }

  .bar {
    width: 3px;
    background: var(--bg3);
  }

  .bar[data-lit='true'] {
    background: var(--fg);
  }

  .bar[data-bar='1'] {
    height: 4px;
  }

  .bar[data-bar='2'] {
    height: 8px;
  }

  .bar[data-bar='3'] {
    height: 12px;
  }

  .none {
    display: flex;
    gap: 2px;
  }

  .none span {
    width: 3px;
    height: 2px;
    background: var(--grey-dim);
  }
</style>
