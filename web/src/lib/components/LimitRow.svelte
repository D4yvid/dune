<script lang="ts">
import StatBar from './StatBar.svelte';

type Window = { pct: number; resets: string };

let {
  name,
  logo,
  session,
  week,
}: {
  name: string;
  logo: string;
  /** The rolling 5-hour window. */
  session: Window;
  week: Window;
} = $props();
</script>

<div class="limit">
  <div class="head">
    <img src={logo} alt="" width="18" height="18" />
    <span class="name">{name}</span>
  </div>
  <StatBar tone="quota" label="5h" name="{name} 5h" value={session.pct} size="small" />
  <StatBar tone="quota" label="week" name="{name} week" value={week.pct} size="small" />
  <p class="resets">5h resets {session.resets} · week {week.resets}</p>
</div>

<style>
  .limit {
    display: grid;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-6);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
  }

  .name {
    color: var(--fg-bright);
  }

  .resets {
    color: var(--grey-dim);
    font-size: var(--text-tiny);
  }
</style>
