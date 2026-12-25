<script lang="ts">
import Badge from '../../components/Badge.svelte';
import SectionHeader from '../../components/SectionHeader.svelte';
import ServerIcon from '../../components/ServerIcon.svelte';
import SidebarItem from '../../components/SidebarItem.svelte';
import KitSection from '../KitSection.svelte';

let project = $state('club-device');
let view = $state('agents');
const long = 'a thread title far too long to fit in the sidebar column';
</script>

{#snippet three()}<Badge tone="red">3</Badge>{/snippet}
{#snippet plan()}<Badge tone="warn">plan</Badge>{/snippet}
{#snippet approve()}<Badge tone="warn">approve</Badge>{/snippet}

<KitSection title="ServerIcon">
  <div class="rail">
    <ServerIcon label="Home / all projects" variant="home" />
    <span class="sep"></span>
    {#each [{ name: 'club-device', pending: 1, working: false }, { name: 'dune', pending: 0, working: true }, { name: 'infra', pending: 1, working: false }] as p (p.name)}
      <ServerIcon
        label={p.name}
        pending={p.pending}
        working={p.working}
        active={project === p.name}
        onclick={() => (project = p.name)}
      />
    {/each}
    <ServerIcon label="many pending" pending={150} />
    <ServerIcon label="quick agents (no project)" variant="agents" />
    <span class="sep"></span>
    <ServerIcon label="New project" variant="add" />
  </div>
</KitSection>

<KitSection title="SidebarItem">
  <div class="side">
    <SectionHeader>club-device ▾</SectionHeader>
    <SidebarItem icon="inbox" badge={three} active={view === 'inbox'} onclick={() => (view = 'inbox')}>Inbox</SidebarItem>
    <SectionHeader>CHANNELS</SectionHeader>
    <SidebarItem icon="hash" active={view === 'agents'} onclick={() => (view = 'agents')}>agents</SidebarItem>
    <SidebarItem sub badge={plan} active={view === 'wa'} onclick={() => (view = 'wa')}>WA login flow</SidebarItem>
    <SidebarItem sub active={view === 'fuzz'} onclick={() => (view = 'fuzz')}>fuzz adb bridge</SidebarItem>
    <SidebarItem sub title={long} onclick={() => (view = 'long')}>{long}</SidebarItem>
    <SidebarItem sub last dim onclick={() => (view = 'closed')}>14 closed</SidebarItem>
    <SectionHeader>VIEWS</SectionHeader>
    <SidebarItem icon="smartphone" onclick={() => (view = 'device')}>device live</SidebarItem>
    <SidebarItem icon="test-tube" onclick={() => (view = 'tests')}>test board</SidebarItem>
    <SectionHeader>DOCS</SectionHeader>
    <SidebarItem icon="file-text" badge={approve} onclick={() => (view = 'plan')}>plan v2: WA login</SidebarItem>
    <SidebarItem icon="notebook" href="#kit-sidebaritem">logbook (link)</SidebarItem>
  </div>
</KitSection>

<style>
  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
    width: var(--rail-w);
    padding: var(--space-4) 0;
    background: var(--bg-rail);
  }

  .sep {
    width: 32px;
    height: 2px;
    background: var(--bg3);
  }

  .side {
    width: var(--side-w);
    padding: var(--space-4) 0;
    background: var(--bg-dim);
    border-right: 1px solid var(--bg3);
  }
</style>
