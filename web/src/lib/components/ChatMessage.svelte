<script lang="ts">
import type { Snippet } from 'svelte';
import Avatar from './Avatar.svelte';

let {
  name,
  avatar,
  time,
  children,
}: { name: string; avatar: string | null; time: string; children: Snippet } = $props();
</script>

<article class="message">
  <span class="pic"><Avatar {name} src={avatar} size={32} /></span>
  <div class="content">
    <header class="head">
      <span class="who">{name}</span>
      <time class="time">{time}</time>
    </header>
    <div class="text">{@render children()}</div>
  </div>
</article>

<style>
  .message {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-5);
    padding: var(--space-4) 0;
  }

  .head {
    display: flex;
    align-items: baseline;
    gap: var(--space-4);
  }

  .who {
    color: var(--fg-bright);
  }

  .time {
    color: var(--grey-dim);
    font-size: var(--text-small);
  }

  .text {
    color: var(--fg);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
