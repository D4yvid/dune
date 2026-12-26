<script lang="ts">
import { machineSettings } from '../../adapters/index.ts';

/** Who used a machine, for what and when: newest first, the running one marked. */
let { id }: { id: string } = $props();

const uses = $derived(machineSettings.history(id));
const when = (at: number) =>
  new Date(at).toLocaleString([], {
    day: 'numeric',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  });
const span = (from: number, to: number | null) =>
  to === null ? 'running' : `${Math.max(1, Math.round((to - from) / 60_000))} min`;
</script>

<ul class="uses">
  {#each uses as use (use.from)}
    <li class="use">
      <span class="agent">{use.agent}</span>
      <span class="what">{use.what}</span>
      <time class="when" datetime={new Date(use.from).toISOString()}>{when(use.from)}</time>
      <span class={['span', { live: use.to === null }]}>{span(use.from, use.to)}</span>
    </li>
  {:else}
    <li class="none">Nobody has used it yet.</li>
  {/each}
</ul>

<style>
  .uses {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .use {
    display: grid;
    grid-template-columns: 8ch minmax(0, 1fr) auto 8ch;
    gap: var(--space-5);
    align-items: baseline;
    padding: var(--space-4) 0;
    border-bottom: 1px solid var(--bg2);
  }

  .use:last-child {
    border-bottom: 0;
  }

  .agent {
    color: var(--fg-bright);
  }

  .what {
    overflow: hidden;
    color: var(--fg);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .when,
  .span {
    color: var(--grey);
    font-size: var(--text-small);
    text-align: right;
  }

  .live {
    color: var(--green);
  }

  .none {
    padding: var(--space-4) 0;
    color: var(--grey-dim);
  }

  @media (max-width: 640px) {
    .use {
      grid-template-columns: 1fr auto;
    }

    .what {
      grid-column: 1 / -1;
      grid-row: 2;
    }
  }
</style>
