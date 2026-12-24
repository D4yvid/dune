<script lang="ts">
import type { ToolStatus } from '../proto/ToolStatus.ts';
import Icon from './Icon.svelte';
import type { TextSize } from './text-size.ts';
import { toolDisplay } from './tool-display.ts';

let {
  name,
  summary,
  status,
  size = 'default',
}: { name: string; summary: string; status: ToolStatus; size?: TextSize } = $props();

const display = $derived(toolDisplay(name));
</script>

<div
  class="tool"
  role="status"
  aria-label="{display.label}: {status}"
  data-status={status}
  data-text={size}
>
  <span class="glyph"><Icon name={display.icon} /></span>
  <span class="call"
    ><span class="name">{display.label}</span><span class="paren">(</span><span class="params"
      >{summary}</span
    ><span class="paren">)</span></span
  >
</div>

<style>
  .tool {
    font-size: var(--size);
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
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

  .glyph {
    align-self: center;
    display: flex;
  }

  .tool[data-status='done'] .glyph {
    color: var(--green);
  }

  .tool[data-status='running'] .glyph {
    color: var(--yellow);
  }

  .tool[data-status='failed'] .glyph {
    color: var(--red);
  }

  .call {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .name {
    color: var(--fg);
  }

  .paren {
    color: var(--grey-dim);
  }
</style>
