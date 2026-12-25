<script lang="ts">
import type { Snippet } from 'svelte';

let {
  covered = false,
  children,
}: {
  covered?: boolean;
  children: Snippet;
} = $props();
</script>

<div data-view-level="" inert={covered || undefined} aria-hidden={covered || undefined}>
  {@render children()}
</div>

<style>
  [data-view-level] {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg0);
  }
</style>
