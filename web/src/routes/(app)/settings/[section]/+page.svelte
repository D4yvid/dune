<script lang="ts">
import { goto } from '$app/navigation';
import { version } from '$app/env';
import { auth, setup } from '#lib/adapters/index.ts';
import Button from '#lib/components/Button.svelte';
import RadioGroup from '#lib/components/RadioGroup.svelte';
import { defaultAgent, pickerAgents } from '#lib/home/agents.ts';
import { section } from '#lib/settings/sections.ts';

let { data }: { data: { section: string } } = $props();

const current = $derived(section(data.section));
const engines = pickerAgents(setup.state().installed);
let chosen = $state(defaultAgent(setup.state()));

function choose(id: string) {
  chosen = id;
  setup.save({ ...setup.state(), defaultAgent: id });
}

async function signOut() {
  await auth.signOut();
  await goto('/login', { replaceState: true });
}
</script>

<section class="page">
  {#if current}
    <h1 class="title">{current.title}</h1>
    {#if current.id === 'account'}
      <p class="hint">Signed in on this device.</p>
      <div><Button variant="danger" onclick={signOut}>Sign out</Button></div>
    {:else if current.id === 'agents'}
      <RadioGroup
        legend="The orchestrator runs on this agent in every chat."
        choices={engines.map((e) => ({ value: e.id, label: e.name, image: e.logo }))}
        value={chosen}
        onchange={choose}
      />
    {:else if current.id === 'about'}
      <p>dune</p>
      <p class="hint">Build {version}</p>
    {:else}
      <p class="hint">Coming soon.</p>
    {/if}
  {:else}
    <h1 class="title">No such section</h1>
    <a href="/settings">All settings</a>
  {/if}
</section>

<style>
  .page {
    flex: 1;
    min-height: 0;
    display: grid;
    align-content: start;
    gap: var(--space-5);
    width: min(100%, 720px);
    padding: var(--space-7);
    overflow-y: auto;
  }

  .title {
    color: var(--fg-bright);
  }

  .hint {
    color: var(--grey);
  }

  a {
    color: var(--purple);
  }

</style>
