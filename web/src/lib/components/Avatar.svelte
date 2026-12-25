<script lang="ts">
import { identicon, paintIdenticon } from './identicon.ts';
import { devicePixels, snapIconSize } from './pixel-grid.svelte.ts';
import StatusSquare, { type Status } from './StatusSquare.svelte';

let {
  name,
  src = null,
  size = 28,
  fit = false,
  status,
}: {
  name: string;
  src?: string | null;
  /** Pixel target, snapped so each identicon pixel covers whole device pixels. */
  size?: number;
  /** Never exceed `size` when snapping (for avatars that must fit a parent box). */
  fit?: boolean;
  status?: Status;
} = $props();

let failed = $state<string | null>(null);
const px = $derived(snapIconSize(size, devicePixels.ratio, 8, fit ? 'fit' : 'nearest'));
const showImage = $derived(Boolean(src) && failed !== src);
const face = $derived(identicon(name).color);

function identiconOf(canvas: HTMLCanvasElement) {
  paintIdenticon(canvas, name);
}
</script>

<span class="avatar" style:width="{px}px" style:height="{px}px">
  {#if showImage && src}
    <img {src} alt={name} width={px} height={px} onerror={() => (failed = src)} />
  {:else}
    {#key name}
      <span class="art" role="img" aria-label={name} style:--face={face}>
        <canvas width="8" height="8" aria-hidden="true" {@attach identiconOf}></canvas>
      </span>
    {/key}
  {/if}
  {#if status}
    <span class="status"><StatusSquare {status} size={10} /></span>
  {/if}
</span>

<style>
  /* A face without a picture sits on a dark shade of its own colour. */
  .art {
    background: color-mix(in srgb, var(--face) 20%, var(--bg-dim));
  }

  .avatar {
    position: relative;
    display: inline-flex;
    flex: none;
    background: var(--bg-dim);
  }

  img,
  .art,
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    image-rendering: pixelated;
  }

  .status {
    position: absolute;
    right: -3px;
    bottom: -3px;
    display: flex;
    outline: 2px solid var(--bg-dim);
  }
</style>
