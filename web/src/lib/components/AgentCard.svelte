<script lang="ts" module>
export type InstallStatus = 'idle' | 'installing' | 'installed' | 'failed';
</script>

<script lang="ts">
import Button from './Button.svelte';
import Icon from './Icon.svelte';
import ProgressBar from './ProgressBar.svelte';

let {
  name,
  description,
  logo,
  status,
  progress,
  oninstall,
}: {
  name: string;
  description: string;
  logo: string;
  status: InstallStatus;
  progress: number;
  oninstall: () => void;
} = $props();
</script>

<article class="card" data-status={status}>
  <img class="logo" src={logo} alt="" width="48" height="48" />
  <div class="text">
    <h2 class="name">{name}</h2>
    <p class="desc">{description}</p>
  </div>
  <div class="action">
    {#if status === 'installing'}
      <ProgressBar value={progress} label="Installing {name}" />
    {:else if status === 'installed'}
      <span class="done"><Icon name="check" /> Installed</span>
    {:else if status === 'failed'}
      <span class="failed">Install failed</span>
      <Button onclick={oninstall} aria-label="Retry installing {name}">Retry</Button>
    {:else}
      <Button variant="primary" onclick={oninstall} aria-label="Install {name}">Install</Button>
    {/if}
  </div>
</article>

<style>
  .card {
    display: grid;
    grid-template-rows: auto 1fr auto;
    gap: var(--space-5);
    padding: var(--space-6);
    border: 1px solid var(--bg3);
    border-left: var(--accent-w) solid var(--bg3);
    background: var(--bg0);
  }

  .card[data-status='installed'] {
    border-left-color: var(--green);
  }

  .card[data-status='failed'] {
    border-left-color: var(--red);
  }

  .name {
    color: var(--fg-bright);
  }

  .desc {
    color: var(--grey);
    font-size: var(--text-small);
  }

  .action {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-4);
    min-height: 28px;
  }

  .action :global(.bar) {
    flex: 1;
  }

  .done {
    display: inline-flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--green);
  }

  .failed {
    color: var(--red);
  }
</style>
