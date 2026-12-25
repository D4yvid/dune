<script lang="ts">
import type { Snippet } from 'svelte';
import type { AgentStatus } from '../proto/AgentStatus.ts';
import Avatar from './Avatar.svelte';
import type { Hue } from './hue.ts';

let {
  name,
  avatar,
  time,
  datetime,
  status,
  tone,
  hover,
  children,
}: {
  name: string;
  avatar: string | null;
  time: string;
  /** Machine-readable time (ISO 8601) behind the shown one. */
  datetime?: string;
  status?: AgentStatus;
  /** The author's team hue, for the name. */
  tone?: Hue;
  /** Wraps the picture, e.g. in an agent hover card; receives the picture. */
  hover?: Snippet<[Snippet]>;
  children: Snippet;
} = $props();
</script>

<article class="message">
  {#snippet picture()}
    <Avatar {name} src={avatar} size={32} {status} />
  {/snippet}
  <span class="pic">{#if hover}{@render hover(picture)}{:else}{@render picture()}{/if}</span>
  <div class="content">
    <header class="head">
      <span class="who" data-hue={tone}>{name}</span>
      <time class="time" {datetime}>{time}</time>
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
    color: var(--hue, var(--fg-bright));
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
