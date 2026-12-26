<script lang="ts">
import { onMount } from 'svelte';

/**
 * A debugging overlay for the installed app's geometry: each box outlined in its colour, with
 * its numbers. Switched from Settings › About.
 */
type Box = { label: string; color: string; rect: DOMRect | null };

let boxes = $state<Box[]>([]);
let facts = $state<string[]>([]);
const refs: Record<string, HTMLElement | null> = $state({});

const size = (r: DOMRect | null) =>
  r ? `${Math.round(r.x)},${Math.round(r.y)} ${Math.round(r.width)}×${Math.round(r.height)}` : '–';

function measure() {
  const vv = window.visualViewport;
  const safe = refs.safe ? getComputedStyle(refs.safe) : null;

  boxes = ['icb', 'safe', 'dvh', 'lvh', 'svh', 'shell'].map((key) => ({
    label: key,
    color: COLORS[key] ?? 'var(--fg)',
    rect:
      key === 'shell'
        ? (document.querySelector('.base-shell')?.getBoundingClientRect() ?? null)
        : (refs[key]?.getBoundingClientRect() ?? null),
  }));

  facts = [
    `window ${window.innerWidth}×${window.innerHeight} · client ${document.documentElement.clientWidth}×${document.documentElement.clientHeight}`,
    `screen ${screen.width}×${screen.height} · dpr ${window.devicePixelRatio}`,
    `visual ${vv ? `${Math.round(vv.width)}×${Math.round(vv.height)} top ${Math.round(vv.offsetTop)}` : '–'} · scrollY ${window.scrollY}`,
    `safe t${safe?.paddingTop} r${safe?.paddingRight} b${safe?.paddingBottom} l${safe?.paddingLeft}`,
    `standalone ${matchMedia('(display-mode: standalone)').matches} · navigator.standalone ${String(Reflect.get(navigator, 'standalone') ?? '–')}`,
    `kb ${getComputedStyle(document.documentElement).getPropertyValue('--pwa-kb-height') || '0'}`,
  ];
}

const COLORS: Record<string, string> = {
  icb: 'var(--blue)',
  safe: 'var(--red)',
  dvh: 'var(--green)',
  lvh: 'var(--yellow)',
  svh: 'var(--purple)',
  shell: 'var(--aqua)',
};

onMount(() => {
  measure();
  const id = setInterval(measure, 500);

  return () => clearInterval(id);
});
</script>

<div class="dbg" aria-hidden="true">
  <div class="probe icb" bind:this={refs.icb}></div>
  <div class="probe safe" bind:this={refs.safe}></div>
  <div class="probe dvh" bind:this={refs.dvh}></div>
  <div class="probe lvh" bind:this={refs.lvh}></div>
  <div class="probe svh" bind:this={refs.svh}></div>
  {#each boxes as box (box.label)}
    {#if box.rect}
      <div class="box" style:left="{box.rect.x}px" style:top="{box.rect.y}px" style:width="{box.rect.width}px" style:height="{box.rect.height}px" style:--c={box.color}></div>
    {/if}
  {/each}
  <div class="panel">
    {#each boxes as box (box.label)}<p style:color={box.color}>{box.label} {size(box.rect)}</p>{/each}
    {#each facts as fact (fact)}<p>{fact}</p>{/each}
  </div>
</div>

<style>
  .dbg {
    position: fixed;
    inset: 0;
    z-index: 2147483646;
    pointer-events: none;
  }

  .probe {
    position: fixed;
    visibility: hidden;
  }

  .icb {
    inset: 0;
  }

  /* Its padding is the safe area; its content box is what is left. */
  .safe {
    inset: 0;
    padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left);
    background-clip: content-box;
  }

  .dvh,
  .lvh,
  .svh {
    top: 0;
    left: 0;
    width: 1px;
  }

  .dvh {
    height: 100dvh;
  }

  .lvh {
    height: 100lvh;
  }

  .svh {
    height: 100svh;
  }

  .box {
    position: fixed;
    box-shadow: inset 0 0 0 2px var(--c);
  }

  .panel {
    position: fixed;
    top: 50%;
    left: var(--space-3);
    right: var(--space-3);
    padding: var(--space-3);
    background: color-mix(in srgb, var(--bg-rail) 85%, transparent);
    font-size: var(--text-tiny);
  }

  .panel p {
    margin: 0;
    color: var(--fg-bright);
  }
</style>
