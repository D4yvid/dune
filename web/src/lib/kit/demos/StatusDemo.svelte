<script lang="ts">
import StatBar from '../../components/StatBar.svelte';
import ToolLine from '../../components/ToolLine.svelte';
import KitSection from '../KitSection.svelte';
import { machines } from '../sample.ts';

const inUse = machines.filter((m) => m.usage !== null);
</script>

<KitSection title="ToolLine">
  <div class="stack">
    <ToolLine
      name="codegraph.rename"
      summary="a.b.c → LoginManager · a.b.d → TokenStore (exact, 31 refs)"
      status="done"
    />
    <ToolLine name="run_task" summary="build · on build-box · queued 1/2" status="running" />
    <ToolLine name="run_task" summary="test · on devbox · exit 101 after 3m12s" status="failed" />
    <ToolLine name="read_file" summary="src/login/TokenStore.kt" status="done" />
    <ToolLine name="web.fetch" summary="developer.android.com/keystore" status="running" />
    <ToolLine name="frobnicate_widgets" summary="unknown tool → tools icon" status="done" />
    <ToolLine name="run_task" summary="default size override" status="done" size="default" />
  </div>
</KitSection>

<KitSection title="StatBar">
  <div class="stack">
    {#each inUse as m (m.id)}
      {#if m.usage}
        <div class="machine">
          <span class="name">{m.name}</span>
          <div class="compact">
            <StatBar value={m.usage.cpu_pct} tone="cpu" compact size="small" />
            <StatBar value={m.usage.mem_pct} tone="mem" compact size="small" />
            <StatBar value={m.usage.disk_pct} tone="disk" compact size="small" />
          </div>
          <StatBar value={m.usage.cpu_pct} tone="cpu" label="cpu" />
          <StatBar value={m.usage.mem_pct} tone="mem" label="mem" />
          <StatBar value={m.usage.disk_pct} tone="disk" label="disk" />
        </div>
      {/if}
    {/each}
    <div class="machine">
      <span class="name">edges</span>
      <StatBar value={0} tone="cpu" label="0" size="small" />
      <StatBar value={100} tone="mem" label="100" size="small" />
      <StatBar value={140} tone="disk" label="140→" size="small" />
    </div>
  </div>
</KitSection>

<style>
  .stack {
    display: grid;
    gap: var(--space-4);
    max-width: 460px;
  }

  .machine {
    display: grid;
    gap: var(--space-2);
  }

  .name {
    color: var(--fg-bright);
  }

  .compact {
    display: flex;
    gap: var(--space-4);
  }
</style>
