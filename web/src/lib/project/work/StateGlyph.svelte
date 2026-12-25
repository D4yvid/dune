<script lang="ts">
import type { WorkItemState } from '../../proto/index.ts';
import { STATE_COLOR, STATE_LABEL } from './work-tone.ts';

/**
 * A work item's state as a 12px pixel glyph on a 2px grid, drawn with rects only (no rotation, no
 * smoothing): dashed for backlog, filling up as it moves, a pixel cross when blocked.
 */
let { state }: { state: WorkItemState } = $props();

type Rect = [x: number, y: number, w: number, h: number];

const FRAME: Rect[] = [
  [0, 0, 12, 2],
  [0, 10, 12, 2],
  [0, 2, 2, 8],
  [10, 2, 2, 8],
];
const DASHED: Rect[] = [
  [0, 0, 4, 2],
  [8, 0, 4, 2],
  [0, 10, 4, 2],
  [8, 10, 4, 2],
  [0, 4, 2, 4],
  [10, 4, 2, 4],
];
const INSIDE: Record<WorkItemState, Rect[]> = {
  backlog: [],
  ready: [],
  in_progress: [[4, 4, 2, 4]],
  review: [
    [4, 4, 4, 2],
    [4, 6, 2, 2],
  ],
  done: [[2, 2, 8, 8]],
  blocked: [],
};

const CROSS: Rect[] = [
  [3, 3, 2, 2],
  [7, 3, 2, 2],
  [5, 5, 2, 2],
  [3, 7, 2, 2],
  [7, 7, 2, 2],
];

const rects = $derived([
  ...(state === 'backlog' ? DASHED : FRAME),
  ...(state === 'blocked' ? CROSS : INSIDE[state]),
]);
</script>

<svg
  class="glyph"
  viewBox="0 0 12 12"
  width="12"
  height="12"
  fill={STATE_COLOR[state]}
  shape-rendering="crispEdges"
  role="img"
  aria-label={STATE_LABEL[state]}
>
  {#each rects as [x, y, w, h], i (i)}<rect {x} {y} width={w} height={h} />{/each}
</svg>

<style>
  .glyph {
    display: block;
    flex: none;
  }
</style>
