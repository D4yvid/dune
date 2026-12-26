<script lang="ts">
import { machineJoin } from '../../adapters/index.ts';
import type { PendingNode } from '../../adapters/machine-join.ts';
import Button from '../../components/Button.svelte';
import Icon from '../../components/Icon.svelte';
import MachineAdded from './MachineAdded.svelte';
import { copyText } from '../../components/context-actions.ts';

/** New node: the join command for its platform, then the node asking to join, then approval. */
let { onback }: { onback: () => void } = $props();

let platform = $state<'unix' | 'windows'>('unix');
let pending = $state<PendingNode | null>(null);
let joined = $state(false);
let copied = $state(false);
const command = $derived(machineJoin.command(platform));

$effect(() => machineJoin.watch((node) => (pending = node)));

const copy = () => {
  void copyText(command);
  copied = true;
};
</script>

<p class="step">New node · step {joined ? 3 : pending ? 2 : 1} of 3</p>

{#if joined && pending}
  <MachineAdded name={pending.hostname} />
{:else}
  <p class="title">Run this on the new machine</p>
  <div class="tabs" role="tablist" aria-label="Platform">
    <button type="button" role="tab" class="tab" aria-selected={platform === 'unix'} onclick={() => (platform = 'unix')}>
      <Icon name="linux" />Linux / macOS
    </button>
    <button type="button" role="tab" class="tab" aria-selected={platform === 'windows'} onclick={() => (platform = 'windows')}>
      <Icon name="monitor" />Windows
    </button>
  </div>
  <div class="command">
    <pre class="command-block">{command}</pre>
    <Button onclick={copy}><Icon name={copied ? 'check' : 'copy'} />{copied ? 'Copied' : 'Copy'}</Button>
  </div>
  {#if platform === 'windows'}<p class="dim">Windows nodes come later; the command is here for when they do.</p>{/if}
  <p class="note"><Icon name="info-box" />The node needs to reach this machine over the network to connect to dune.</p>

  {#if pending}
    <div class="pending" role="status">
      <Icon name="server" size="large" />
      <div class="who">
        <p class="title">{pending.hostname} wants to join</p>
        <p class="dim">{pending.os} · {pending.arch} · from {pending.address}</p>
      </div>
      <Button onclick={() => (pending = null)}>Refuse</Button>
      <Button
        variant="primary"
        onclick={() => {
          if (pending) machineJoin.approve(pending.id);

          joined = true;
        }}><Icon name="check" />Let it join</Button
      >
    </div>
  {:else}
    <p class="waiting" role="status"><Icon name="loader" />Waiting for the node to connect…</p>
  {/if}
  <div class="foot"><Button onclick={onback}><Icon name="chevron-left" />Back</Button></div>
{/if}

<style>
  .tabs {
    display: flex;
    gap: var(--space-2);
    margin: var(--space-5) 0 0;
  }

  .tab {
    display: inline-flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: 36px;
    padding: 0 var(--space-5);
    border: 0;
    border-bottom: var(--accent-w) solid transparent;
    background: none;
    color: var(--grey);
    font: inherit;
    cursor: pointer;
  }

  .tab[aria-selected='true'] {
    border-bottom-color: var(--purple);
    color: var(--fg-bright);
  }

  .command {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    margin: var(--space-3) 0;
  }

  .command pre {
    flex: 1;
    min-width: 0;
    margin: 0;
  }

  .note,
  .waiting {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    margin: var(--space-5) 0;
    color: var(--yellow);
  }

  .waiting {
    color: var(--grey);
  }

  .pending {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-5);
    margin: var(--space-6) 0;
    padding: var(--space-6);
    border: 1px solid var(--purple);
    background: var(--bg-purple);
  }

  .who {
    flex: 1;
    min-width: 200px;
  }

  .foot {
    margin-top: var(--space-6);
  }
</style>
