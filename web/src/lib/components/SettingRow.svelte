<script lang="ts">
import type { Snippet } from 'svelte';

/** One option of a settings page: its name and a line about it on the left, its control on the right. */
let {
  label,
  description,
  stacked = false,
  compact = false,
  children,
}: {
  label: string;
  description?: string;
  /** The control under the text instead of beside it: a long text field, a list. */
  stacked?: boolean;
  /** A small control (a toggle, a checkbox, a status) that stays beside the text on phones too. */
  compact?: boolean;
  children?: Snippet;
} = $props();
</script>

<div class={['row', { stacked, compact }]}>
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

  /* A line between rows; none after the last. */
  .row:last-child {
    border-bottom: 0;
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

  .stacked .control > :global(*) {
    width: 100%;
  }

  /* Phones: a field, a select or a slider goes under the text, full width; small controls stay beside it. */
  @media (max-width: 720px) {
    .row:not(.compact) {
      flex-direction: column;
      align-items: stretch;
      gap: var(--space-3);
    }

    .row:not(.compact) .control > :global(*) {
      width: 100%;
    }
  }
</style>
