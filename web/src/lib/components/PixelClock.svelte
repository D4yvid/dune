<script lang="ts">
import { onMount } from 'svelte';
import { CLOCK_GRID, clockPixels } from './pixel-clock.ts';

/**
 * A pixel analog clock. Give `time` to show a fixed time; without it the clock
 * shows now and ticks once a second (a whole frame per second, never a tween).
 */
let {
  time,
  scale = 5,
  label = 'Clock',
}: {
  time?: { hours: number; minutes: number; seconds?: number };
  scale?: number;
  label?: string;
} = $props();

let now = $state(new Date());

onMount(() => {
  if (time) return;

  const timer = setInterval(() => (now = new Date()), 1000);

  return () => clearInterval(timer);
});

const shown = $derived(
  time ?? { hours: now.getHours(), minutes: now.getMinutes(), seconds: now.getSeconds() },
);
const pixels = $derived(clockPixels(shown.hours, shown.minutes, shown.seconds));
const size = $derived(CLOCK_GRID * Math.max(1, Math.round(scale)));
</script>

<svg
  class="pixel-clock"
  width={size}
  height={size}
  viewBox="0 0 {CLOCK_GRID} {CLOCK_GRID}"
  shape-rendering="crispEdges"
  role="img"
  aria-label="{label}: {String(shown.hours).padStart(2, '0')}:{String(shown.minutes).padStart(2, '0')}"
>
  {#each pixels as p (`${p.x},${p.y}`)}<rect x={p.x} y={p.y} width="1" height="1" class={p.part} />{/each}
</svg>

<style>
  .pixel-clock {
    display: block;
  }

  .face {
    fill: var(--bg0);
  }

  .rim {
    fill: var(--bg3);
  }

  .tick {
    fill: var(--grey-dim);
  }

  .major,
  .hour {
    fill: var(--fg);
  }

  .minute {
    fill: var(--fg-bright);
  }

  .second,
  .hub {
    fill: var(--red);
  }
</style>
