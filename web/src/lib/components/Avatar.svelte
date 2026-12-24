<script lang="ts">
import { paintIdenticon } from './identicon.ts';
import StatusSquare, { type Status } from './StatusSquare.svelte';

let {
  name,
  src = null,
  size = 28,
  status,
}: {
  name: string;
  src?: string | null;
  size?: 14 | 22 | 28 | 36 | 44;
  status?: Status;
} = $props();

let failed = $state<string | null>(null);
const showImage = $derived(Boolean(src) && failed !== src);

function identiconOf(canvas: HTMLCanvasElement) {
  paintIdenticon(canvas, name);
}
</script>

<span class="avatar" style:width="{size}px" style:height="{size}px">
  {#if showImage && src}
    <img {src} alt={name} width={size} height={size} onerror={() => (failed = src)} />
  {:else}
    {#key name}
      <span class="art" role="img" aria-label={name}>
        <canvas width="8" height="8" aria-hidden="true" {@attach identiconOf}></canvas>
      </span>
    {/key}
  {/if}
  {#if status}
    <span class="status"><StatusSquare {status} size={10} /></span>
  {/if}
</span>

<style>
  .avatar {
    position: relative;
    display: inline-flex;
    flex: none;
    background: var(--bg1);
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
