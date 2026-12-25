<script lang="ts">
import { PRIORITY_LABEL } from './work-tone.ts';

/** Urgent is an orange square with a bang; high, medium and low are three pixel bars lit to their level; none is a dash row. */
let { priority }: { priority: number } = $props();

const lit = $derived(priority === 2 ? 3 : priority === 3 ? 2 : priority === 4 ? 1 : 0);
</script>

<span class="priority" role="img" aria-label={PRIORITY_LABEL[priority] ?? PRIORITY_LABEL[0]}>
  {#if priority === 1}
    <span class="urgent">!</span>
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
    display: grid;
    place-items: center;
    width: 14px;
    height: 14px;
    background: var(--orange);
    color: var(--bg-dim);
    line-height: 1;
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
