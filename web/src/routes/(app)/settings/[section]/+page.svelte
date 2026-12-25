<script lang="ts">
import { goto } from '$app/navigation';
import { version } from '$app/env';
import { auth, setup } from '#lib/adapters/index.ts';
import Button from '#lib/components/Button.svelte';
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
      <fieldset class="choices">
        <legend class="hint">The orchestrator runs on this agent in every chat.</legend>
        {#each engines as engine (engine.id)}
          <label class="choice">
            <input type="radio" name="default-agent" checked={chosen === engine.id} onchange={() => choose(engine.id)} />
            <img src={engine.logo} alt="" width="18" height="18" />
            {engine.name}
          </label>
        {/each}
      </fieldset>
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

  .choices {
    display: grid;
    gap: var(--space-3);
    margin: 0;
    padding: 0;
    border: 0;
  }

  .choices legend {
    margin-bottom: var(--space-4);
  }

  .choice {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: 32px;
    cursor: pointer;
  }

  .choice input {
    accent-color: var(--purple);
  }
</style>
