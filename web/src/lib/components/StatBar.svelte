<script lang="ts" module>
import type { IconName } from '../icons/paths.ts';

export type StatTone = 'cpu' | 'mem' | 'disk' | 'quota';

export function clampPct(n: number): number {
  if (Number.isNaN(n)) return 0;

  return Math.min(100, Math.max(0, Math.round(n)));
}

const ICONS: Record<StatTone, IconName> = {
  cpu: 'cpu',
  mem: 'memory-stick',
  disk: 'database',
  quota: 'clock',
};
</script>

<script lang="ts">
  import Icon from './Icon.svelte';
  import type { TextSize } from './text-size.ts';

  let {
    value,
    tone,
    label,
    name,
    compact = false,
    size = 'default',
  }: {
    value: number;
    tone: StatTone;
    label?: string;
    /** The meter's accessible name, when the visible label alone is not enough. */
    name?: string;
    compact?: boolean;
    size?: TextSize;
  } = $props();

  const pct = $derived(clampPct(value));
</script>

<div
  class={['stat', { compact }]}
  role="meter"
  aria-label={name ?? label ?? tone}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={pct}
  data-tone={tone}
  data-text={size}
>
  <Icon name={ICONS[tone]} />
  {#if !compact}
    <span class="label">{label ?? tone}</span>
    <span class="track"><span class="fill" style:width="{pct}%"></span></span>
  {/if}
  <span class="pct">{pct}%</span>
</div>

<style>
  .stat {
    font-size: var(--size);
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--grey);
  }

  .stat :global(.icon) {
    color: var(--tone);
  }

  .stat[data-tone='cpu'] {
    --tone: var(--blue);
  }

  .stat[data-tone='mem'] {
    --tone: var(--purple);
  }

  .stat[data-tone='disk'] {
    --tone: var(--green);
  }

  .stat[data-tone='quota'] {
    --tone: var(--aqua);
  }

  .compact {
    display: inline-flex;
    gap: var(--space-1);
    color: var(--fg);
  }

  .label {
    width: 4ch;
  }

  /* The icon sits 4px from its label; the rest keeps 6px. */
  .track,
  .pct {
    margin-left: var(--space-1);
  }

  .track {
    flex: 1;
    height: 4px;
    background: var(--bg0);
  }

  .fill {
    display: block;
    height: 100%;
    background: var(--tone);
  }

  .pct {
    min-width: 4ch;
    text-align: right;
  }

  .compact .pct {
    min-width: 0;
    margin-left: 0;
  }
</style>
