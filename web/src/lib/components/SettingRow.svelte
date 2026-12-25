<script lang="ts">
import type { Snippet } from 'svelte';

/** One option of a settings page: its name and a line about it on the left, its control on the right. */
let {
  label,
  description,
  stacked = false,
  children,
}: {
  label: string;
  description?: string;
  /** The control under the text instead of beside it: a long text field, a list. */
  stacked?: boolean;
  children?: Snippet;
} = $props();
</script>

<div class={['row', { stacked }]}>
  <div class="text">
    <p class="label">{label}</p>
    {#if description}<p class="description">{description}</p>{/if}
  </div>
  {#if children}<div class="control">{@render children()}</div>{/if}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-7);
    min-height: 56px;
    padding: var(--space-4) 0;
    border-bottom: 1px solid var(--bg2);
  }

  .stacked {
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-3);
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  .label {
    color: var(--fg-bright);
  }

  .description {
    color: var(--grey);
  }

  .control {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-4);
  }

  .stacked .control {
    flex: auto;
  }
</style>
