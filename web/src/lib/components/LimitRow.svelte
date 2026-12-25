<script lang="ts">
import Icon from './Icon.svelte';
import StatBar from './StatBar.svelte';

type Window = { pct: number; resets: string };

let {
  name,
  logo,
  session,
  week,
  open = $bindable(false),
}: {
  name: string;
  logo: string;
  /** The rolling 5-hour window. */
  session: Window;
  week: Window;
  /** Closed shows only the 5-hour use; open adds every limit and when each resets. */
  open?: boolean;
} = $props();

const id = $props.id();
</script>

<div class="limit side-card">
  <button type="button" class="head" aria-expanded={open} aria-controls="{id}-more" onclick={() => (open = !open)}>
    <img src={logo} alt="" width="18" height="18" />
    <span class="name">{name}</span>
    <span class="pct" aria-label="5-hour use">{session.pct}%</span>
    <span class="chevron" data-open={open}><Icon name="chevron-down" /></span>
  </button>
  {#if open}
    <div class="more" id="{id}-more">
      <StatBar tone="quota" label="5h" name="{name} 5h" value={session.pct} size="small" />
      <StatBar tone="quota" label="week" name="{name} week" value={week.pct} size="small" />
      <p class="resets">5h resets {session.resets} · week {week.resets}</p>
    </div>
  {/if}
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    width: 100%;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .name {
    flex: 1;
    color: var(--fg-bright);
  }

  .pct {
    color: var(--aqua);
  }

  /* A quarter turn, snapped: no tween through in-between angles. */
  .chevron {
    display: flex;
    color: var(--grey);
    transform: rotate(-90deg);
  }

  .chevron[data-open='true'] {
    transform: none;
  }

  .more {
    display: grid;
    gap: var(--space-1);
    margin-top: var(--space-3);
  }

  .resets {
    color: var(--grey-dim);
    font-size: var(--text-tiny);
  }
</style>
