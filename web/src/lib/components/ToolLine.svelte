<script lang="ts">
import type { ToolStatus } from '../proto/ToolStatus.ts';
import type { TextSize } from './text-size.ts';

let {
  name,
  summary,
  status,
  size = 'default',
}: { name: string; summary: string; status: ToolStatus; size?: TextSize } = $props();
</script>

<div class="tool" role="status" aria-label="{name}: {status}" data-status={status} data-text={size}>
  <span class="name">{name}</span>
  <span class="summary">{summary}</span>
</div>

<style>
  .tool {
    font-size: var(--size);
    display: flex;
    flex-wrap: wrap;
    gap: 0 1ch;
    margin-top: var(--space-2);
    padding: var(--space-2) var(--space-4);
    border-left: var(--accent-w) solid var(--bg3);
    background: var(--bg-dim);
    color: var(--grey);
  }

  .tool[data-status='done'] {
    border-left-color: var(--green);
  }

  .tool[data-status='running'] {
    border-left-color: var(--yellow);
  }

  .tool[data-status='failed'] {
    border-left-color: var(--red);
  }

  .name {
    color: var(--fg);
  }

  .summary {
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
