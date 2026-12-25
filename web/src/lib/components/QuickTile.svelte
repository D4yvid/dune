<script lang="ts">
import type { IconName } from '../icons/paths.ts';
import Icon from './Icon.svelte';

let {
  icon,
  title,
  description,
  href,
}: { icon: IconName; title: string; description: string; href: string } = $props();
</script>

<a class="tile" {href}>
  <span class="glyph"><Icon name={icon} size="large" /></span>
  <span class="text">
    <span class="name">{title}</span>
    <span class="desc">{description}</span>
  </span>
</a>

<style>
  .tile {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    padding: var(--space-5);
    border: 1px solid var(--bg3);
    border-left: var(--accent-w) solid var(--purple);
    background: var(--bg0);
    color: var(--fg);
    font-size: var(--text);
    text-align: left;
    text-decoration: none;
  }

  .tile:hover {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .glyph {
    display: flex;
    flex: none;
    color: var(--purple);
  }

  .text {
    display: grid;
    min-width: 0;
  }

  .desc {
    overflow: hidden;
    color: var(--grey);
    font-size: var(--text-small);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
