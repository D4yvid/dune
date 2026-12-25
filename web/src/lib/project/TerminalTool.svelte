<script lang="ts">
import { tick } from 'svelte';

/** A shell in the project, with the owner's nix packages: the orchestrator's own terminal. */
let { projectId }: { projectId: string } = $props();

type Line = { kind: 'in' | 'out'; text: string };

const prompt = $derived(`owner@${projectId}:/work/${projectId}$`);
let lines = $state<Line[]>([
  {
    kind: 'out',
    text: 'dune terminal · nix packages from your profile · same shell the orchestrator uses',
  },
]);
let command = $state('');
let screen = $state<HTMLElement | null>(null);

async function run(event: SubmitEvent) {
  event.preventDefault();
  const text = command.trim();
  command = '';

  if (text === '') return;

  if (text === 'clear') {
    lines = [];

    return;
  }

  lines = [
    ...lines,
    { kind: 'in', text },
    {
      kind: 'out',
      text: 'local mode: no daemon, so nothing runs. Connect dune to a daemon to use the terminal.',
    },
  ];

  await tick();

  if (screen) screen.scrollTop = screen.scrollHeight;
}
</script>

<div class="terminal" bind:this={screen}>
  {#each lines as line, i (i)}
    <p class={['line', line.kind]}>{#if line.kind === 'in'}<span class="prompt">{prompt}</span> {/if}{line.text}</p>
  {/each}
  <form class="input" onsubmit={run}>
    <label class="prompt" for="terminal-input">{prompt}</label>
    <input id="terminal-input" autocomplete="off" spellcheck="false" bind:value={command} />
  </form>
</div>

<style>
  .terminal {
    min-height: 100%;
    padding: var(--space-5) var(--space-6);
    background: var(--bg-rail);
    color: var(--fg);
    overflow-y: auto;
  }

  .line {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .out {
    color: var(--grey);
  }

  .prompt {
    color: var(--green);
  }

  .input {
    display: flex;
    gap: var(--space-3);
  }

  /* Inputs stay at 16px or more, so phones do not zoom on focus. */
  .input input {
    flex: 1;
    min-width: 0;
    padding: 0;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--fg-bright);
    font: inherit;
    font-size: var(--text);
  }
</style>
