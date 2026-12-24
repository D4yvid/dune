<script lang="ts">
import { type IconName, iconPaths } from '../icons/paths.ts';
import { devicePixels, snapIconSize, TEXT_PX } from './pixel-grid.svelte.ts';
import type { TextSize } from './text-size.ts';

let {
  name,
  size = 12,
  label,
}: {
  name: IconName;
  /** A text size to sit beside, or a pixel target; snapped to whole device pixels. */
  size?: TextSize | number;
  label?: string;
} = $props();

const px = $derived(
  snapIconSize(typeof size === 'number' ? size : TEXT_PX[size], devicePixels.ratio),
);
</script>

<svg
  class="icon"
  xmlns="http://www.w3.org/2000/svg"
  viewBox="0 0 24 24"
  width={px}
  height={px}
  fill="currentColor"
  shape-rendering="crispEdges"
  role={label ? 'img' : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : 'true'}
>
  {@html iconPaths[name]}
</svg>

<style>
  .icon {
    flex: none;
    display: inline-block;
    vertical-align: middle;
  }
</style>
