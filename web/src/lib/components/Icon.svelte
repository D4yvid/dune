<script lang="ts">
import { type IconName, iconPaths } from '../icons/paths.ts';
import { devicePixels, snapIconSize } from './pixel-grid.svelte.ts';

/** The named icon sizes, in CSS pixels, drawn at exactly that size. */
const NAMED = { normal: 18, large: 22 } as const;

let {
  name,
  size = 'normal',
  snap = true,
  label,
}: {
  name: IconName;
  /** 'normal' (18px) or 'large' (22px), exact; or a pixel target, snapped to whole device pixels. */
  size?: keyof typeof NAMED | number;
  /** Off: keep the exact size, for a size chosen by eye that the grid would round away. */
  snap?: boolean;
  label?: string;
} = $props();

const px = $derived.by(() => {
  if (typeof size === 'string') return NAMED[size];

  return snap ? snapIconSize(size, devicePixels.ratio) : size;
});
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
