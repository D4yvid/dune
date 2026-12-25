<script lang="ts">
import AgentCard from '../../components/AgentCard.svelte';
import OptionRow from '../../components/OptionRow.svelte';
import PresetTile from '../../components/PresetTile.svelte';
import ProgressBar from '../../components/ProgressBar.svelte';
import StepFooter from '../../components/StepFooter.svelte';
import { agents, tools } from '../../onboarding/catalog.ts';
import KitSection from '../KitSection.svelte';

const [claude, codex, antigravity] = agents;
const [gh, glab, docker] = tools;
let checked = $state(true);
</script>

<KitSection title="AgentCard">
  <div class="grid">
    {#if claude && codex && antigravity}
      <AgentCard {...claude} status="idle" progress={0} oninstall={() => {}} />
      <AgentCard {...codex} status="installing" progress={42} oninstall={() => {}} />
      <AgentCard {...antigravity} status="installed" progress={100} oninstall={() => {}} />
      <AgentCard {...claude} status="failed" progress={30} oninstall={() => {}} />
    {/if}
  </div>
</KitSection>

<KitSection title="PresetTile">
  <div class="grid">
    <PresetTile name="Kubernetes" description="Clusters, charts and containers" icon="ship" state="on" onclick={() => {}} />
    <PresetTile name="Web" description="Repos and containers" icon="globe" state="mixed" onclick={() => {}} />
    <PresetTile name="AWS" description="Amazon Web Services and IaC" icon="cloud" state="off" onclick={() => {}} />
  </div>
</KitSection>

<KitSection title="OptionRow">
  <div class="list">
    {#if gh && glab && docker}
      <OptionRow {...gh} bind:checked />
      <OptionRow {...glab} checked={false} />
      <OptionRow {...docker} checked={false} />
    {/if}
  </div>
</KitSection>

<KitSection title="ProgressBar">
  <div class="list">
    <ProgressBar value={0} label="empty" />
    <ProgressBar value={42} label="partial" />
    <ProgressBar value={100} label="full" />
  </div>
</KitSection>

<KitSection title="StepFooter">
  <StepFooter step={1} total={3} onback={() => {}} onskip={() => {}} oncontinue={() => {}} />
</KitSection>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: var(--space-5);
  }

  .list {
    display: grid;
    gap: var(--space-3);
    max-width: 520px;
  }
</style>
