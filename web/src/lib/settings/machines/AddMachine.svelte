<script lang="ts">
import Icon from '../../components/Icon.svelte';
import AddNode from './AddNode.svelte';
import AddSsh from './AddSsh.svelte';

/**
 * Adding a machine to dune, in the onboarding's style: two cards, then the steps of the one
 * picked. A machine always joins the whole of dune; projects then take it from there.
 */
let step = $state<'choose' | 'node' | 'ssh'>('choose');

const CARDS = [
  {
    id: 'node',
    icon: 'server',
    name: 'New node',
    description:
      'Install dune node on it: it runs tasks and terminals, and reports its health live.',
  },
  {
    id: 'ssh',
    icon: 'terminal',
    name: 'SSH only',
    description:
      'Nothing installed: dune runs commands on it over SSH. For servers like production.',
  },
] as const;
</script>

<div class="add-machine">
{#if step === 'choose'}
  <div class="intro">
    <p class="title">How does it join?</p>
    <p class="dim">Every project can use it once it is here; each picks it from its own settings.</p>
  </div>
  <div class="cards">
    {#each CARDS as card (card.id)}
      <button type="button" class="card-choice" onclick={() => (step = card.id)}>
        <span class="glyph"><Icon name={card.icon} size="large" /></span>
        <span class="name">{card.name}</span>
        <span class="dim">{card.description}</span>
      </button>
    {/each}
  </div>
{:else if step === 'node'}
  <AddNode onback={() => (step = 'choose')} />
{:else}
  <AddSsh onback={() => (step = 'choose')} />
{/if}
</div>

<style>
  /* Shared by the steps (AddNode, AddSsh). */
  .add-machine :global(p) {
    margin: 0;
  }

  .add-machine :global(.step) {
    margin: var(--space-6) 0 var(--space-3);
    color: var(--grey);
    font-size: var(--text-small);
  }

  .add-machine :global(.title) {
    color: var(--fg-bright);
    font-weight: 700;
  }

  .add-machine :global(.dim) {
    color: var(--grey);
  }

  .intro {
    display: grid;
    gap: var(--space-2);
    margin: var(--space-7) 0;
    text-align: center;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-6);
  }

  @media (max-width: 640px) {
    .cards {
      grid-template-columns: 1fr;
    }
  }

  .card-choice {
    display: grid;
    justify-items: center;
    gap: var(--space-4);
    padding: calc(2 * var(--space-7)) var(--space-7);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    color: var(--fg);
    font: inherit;
    text-align: center;
    cursor: pointer;
  }

  .card-choice:hover {
    border-color: var(--purple);
    background: var(--bg1);
  }

  .glyph {
    color: var(--purple);
  }

  .name {
    color: var(--fg-bright);
    font-weight: 700;
  }
</style>
