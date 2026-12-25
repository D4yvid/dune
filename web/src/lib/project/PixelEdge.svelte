<script lang="ts" module>
import type { Clause } from './machine-layout.ts';

export type PixelEdgeData = {
  /** A palette token: each move gets its own colour. */
  color: string;
  /** How far from the middle of the state the line leaves, so siblings never share a line. */
  exit: number;
  /** How far past the source the line turns, in px: siblings turn at their own step. */
  turn: number;
  clauses: Clause[];
};
</script>

<script lang="ts">
import { BaseEdge, type Edge, EdgeLabel, type EdgeProps } from '@xyflow/svelte';
import Icon from '../components/Icon.svelte';

/** A move drawn on the pixel grid: square turns, whole pixels, a stepped arrowhead. */
let { id, sourceX, sourceY, targetX, targetY, data }: EdgeProps<Edge<PixelEdgeData>> = $props();

const ARROW = 8;
const sx = $derived(Math.round(sourceX));
const sy = $derived(Math.round(sourceY + (data?.exit ?? 0)));
const tx = $derived(Math.round(targetX) - ARROW);
const ty = $derived(Math.round(targetY));
const cx = $derived(Math.min(tx, sx + Math.round(data?.turn ?? 16)));
const path = $derived(`M ${sx} ${sy} H ${cx} V ${ty} H ${tx}`);
/** Four columns, each a step shorter: a pixel triangle pointing right. */
const arrow = $derived(
  [4, 3, 2, 1].map((h, i) => `M ${tx + i * 2} ${ty - h} h 2 v ${h * 2} h -2 z`).join(' '),
);
</script>

<g class="pixel-edge" style:--edge="var(--{data?.color ?? 'grey'})">
  <BaseEdge {id} {path} />
  <path class="arrow" d={arrow} />
</g>
{#if data?.clauses.length}
  <EdgeLabel x={Math.round((cx + tx) / 2)} y={ty} class="pixel-edge-label" style="--edge: var(--{data.color})">
    {#each data.clauses as c, i (i)}<span class="clause"><Icon name={c.icon} size={14} />{c.text}</span>{/each}
  </EdgeLabel>
{/if}

<style>
  .pixel-edge :global(.svelte-flow__edge-path) {
    stroke: var(--edge);
    stroke-width: 2;
    stroke-linecap: square;
    stroke-linejoin: miter;
    shape-rendering: crispEdges;
  }

  .clause {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }

  .clause + .clause {
    margin-left: var(--space-3);
  }

  .arrow {
    fill: var(--edge);
    shape-rendering: crispEdges;
  }
</style>
