<script lang="ts">
import { type IconName, iconPaths } from '../icons/paths.ts';

let {
  name,
  size = 16,
  label,
}: {
  name: IconName;
  /** Pixel size; multiples of 12 keep the 24px grid crisp. */
  size?: number;
  label?: string;
} = $props();
</script>

<svg
  class="icon"
  xmlns="http://www.w3.org/2000/svg"
  viewBox="0 0 24 24"
  width={size}
  height={size}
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
    vertical-align: -3px;
  }
</style>
