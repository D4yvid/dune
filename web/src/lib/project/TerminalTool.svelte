<script lang="ts">
import '@xterm/xterm/css/xterm.css';
import { onMount } from 'svelte';
import { attachTerminal } from './terminal/sessions.svelte.ts';

/** Shows one open terminal; the shell itself outlives this view (see sessions.svelte.ts). */
let { projectId, tabId }: { projectId: string; tabId: string } = $props();

let host = $state<HTMLElement | null>(null);

onMount(() => {
  let detach = () => {};
  let gone = false;

  if (host) {
    void attachTerminal(projectId, tabId, host).then((off) => {
      if (gone) off();
      else detach = off;
    });
  }

  return () => {
    gone = true;
    detach();
  };
});
</script>

<div class="terminal" bind:this={host} aria-label="Terminal"></div>

<style>
  .terminal {
    height: 100%;
    padding: var(--space-4) var(--space-5);
    background: var(--bg-rail);
  }

  .terminal :global(.xterm-host),
  .terminal :global(.xterm) {
    height: 100%;
  }
</style>
