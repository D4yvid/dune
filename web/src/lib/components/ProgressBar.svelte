<script lang="ts">
let { value, label }: { value: number; label: string } = $props();

const pct = $derived(Number.isFinite(value) ? Math.round(Math.min(100, Math.max(0, value))) : 0);
</script>

<div
  class="bar"
  role="progressbar"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={pct}
  style:--pct={pct}
>
  <span class="fill"></span>
</div>

<style>
  .bar {
    height: 6px;
    background: var(--bg3);
  }

  /* Whole pixels only: the fill snaps to the pixel grid as it grows. */
  .fill {
    display: block;
    /* Fallback first: browsers without round() keep the plain width. */
    width: calc(var(--pct) * 1%);
    width: round(down, calc(var(--pct) * 1%), 1px);
    height: 100%;
    background: var(--purple);
  }
</style>
