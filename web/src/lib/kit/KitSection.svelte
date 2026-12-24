<script lang="ts">
import type { Snippet } from 'svelte';

let { title, children }: { title: string; children: Snippet } = $props();

const id = $derived(`kit-${title.toLowerCase().replace(/[^a-z0-9]+/g, '-')}`);
</script>

<section class="kit-section" aria-labelledby={id}>
  <h2 {id} class="kit-title">{title}</h2>
  <div class="kit-panel">
    {@render children()}
  </div>
</section>

<style>
  .kit-section {
    margin-bottom: var(--space-7);
  }

  .kit-title {
    padding: var(--space-4) 0 var(--space-2);
    font-size: var(--text-tiny);
    font-weight: 400;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--grey);
  }

  .kit-panel {
    padding: var(--space-5) var(--space-6);
    background: var(--bg0);
    border-left: var(--accent-w) solid var(--bg3);
  }
</style>
