<script lang="ts">
import type { ToolStatus } from '../proto/ToolStatus.ts';
import Icon from './Icon.svelte';
import type { TextSize } from './text-size.ts';
import { middleEllipsis } from './middle-ellipsis.ts';
import { toolDisplay } from './tool-display.ts';

let {
  name,
  summary,
  status,
  size = 'small',
  oneLine = false,
}: {
  name: string;
  summary: string;
  status: ToolStatus;
  size?: TextSize;
  /** One line, the arguments cut in the middle when they do not fit (the full call in its tooltip). */
  oneLine?: boolean;
} = $props();

const display = $derived(toolDisplay(name));
</script>

<div
  class={['tool', { 'one-line': oneLine }]}
  role="status"
  aria-label="{display.label}: {status}"
  data-status={status}
  data-text={size}
  data-tooltip={oneLine ? `${display.label}(${summary})` : undefined}
>
  <span class="glyph"><Icon name={display.icon} /></span>
  <span class="call"
    ><span class="name">{display.label}</span><span class="paren">(</span>{#if oneLine}<span class="params" {@attach middleEllipsis(summary)}></span
      >{:else}<span class="params">{summary}</span>{/if}<span class="paren">)</span></span
  >
</div>

<style>
  .tool {
    font-size: var(--size);
    display: flex;
    align-items: baseline;
    gap: var(--icon-gap);
    margin-top: var(--space-2);
    padding: var(--space-2) var(--space-4);
    border: 1px solid color-mix(in srgb, var(--tone, var(--grey)) 45%, var(--bg-dim));
    background: var(--bg-dim);
    color: var(--grey);
  }

  .one-line {
    min-width: 0;
  }

  .one-line .call {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }

  /* --tone is the icon's colour; the thin border takes a softer shade of it. */
  .tool[data-status='done'] {
    --tone: var(--green);
  }

  .tool[data-status='running'] {
    --tone: var(--yellow);
  }

  .tool[data-status='failed'] {
    --tone: var(--red);
  }

  .glyph {
    align-self: center;
    display: flex;
    color: var(--tone, var(--grey));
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
