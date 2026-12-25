<script lang="ts">
import '@xterm/xterm/css/xterm.css';
import { onMount } from 'svelte';
import { projectSettings, workspace } from '../adapters/index.ts';
import { DemoShell } from './terminal/demo-shell.ts';
import { gruvboxTheme } from './terminal/theme.ts';

/** A shell in the project, with the owner's nix packages: xterm.js over a local demo shell for now. */
let { projectId }: { projectId: string } = $props();

let host = $state<HTMLElement | null>(null);

onMount(() => {
  let disposed = false;
  let cleanup = () => {};

  void (async () => {
    const [{ Terminal }, { FitAddon }] = await Promise.all([
      import('@xterm/xterm'),
      import('@xterm/addon-fit'),
    ]);

    await document.fonts?.ready;

    if (disposed || !host) return;

    const style = getComputedStyle(host);
    const token = (name: string) => style.getPropertyValue(name).trim();
    const term = new Terminal({
      theme: gruvboxTheme(token),
      fontFamily: token('--font-mono'),
      fontSize: Math.round(Number.parseFloat(token('--text')) || 16),
      cursorBlink: false,
      cursorStyle: 'block',
      scrollback: 5000,
    });

    const fit = new FitAddon();
    const shell = new DemoShell({
      project: projectId,
      files: workspace.files(projectId),
      packages: projectSettings.get(projectId).nixPackages.split(/\s+/).filter(Boolean),
    });

    term.loadAddon(fit);
    term.open(host);
    fit.fit();
    term.write(shell.banner());
    term.onData((data) => term.write(shell.input(data)));
    term.focus();

    const resize = new ResizeObserver(() => fit.fit());
    resize.observe(host);
    cleanup = () => {
      resize.disconnect();
      term.dispose();
    };
  })();

  return () => {
    disposed = true;
    cleanup();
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

  .terminal :global(.xterm) {
    height: 100%;
  }
</style>
