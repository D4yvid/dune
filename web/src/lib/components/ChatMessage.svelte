<script lang="ts">
import type { Snippet } from 'svelte';
import type { AgentStatus } from '../proto/AgentStatus.ts';
import Avatar from './Avatar.svelte';
import { contextActions, copyRich } from './context-actions.ts';
import { serialize } from './rich-text.ts';
import type { Hue } from './hue.ts';

let {
  name,
  avatar,
  time,
  datetime,
  status,
  tone,
  continued = false,
  small = false,
  id,
  marked = false,
  hover,
  onname,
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
  /** Follows the same author's message within a minute: no picture or name, tight to it. */
  continued?: boolean;
  /** A smaller message for a preview card: a smaller picture, small text. */
  small?: boolean;
  /** The message's id, as `data-message`, for a link that opens the chat on it. */
  id?: string;
  /** The message a link opened the chat on. */
  marked?: boolean;
  /** Wraps the picture, e.g. in an agent hover card; receives the picture. */
  hover?: Snippet<[Snippet]>;
  /** A click on the author's name: the chat puts a mention of them in its composer. */
  onname?: () => void;
  children: Snippet;
} = $props();

let text = $state<HTMLElement | null>(null);
</script>

<article
  class={['message', { continued, small, marked }]}
  data-message={id}
  aria-label="{name}, {time}"
  {@attach contextActions(() => [{ label: 'Copy message', icon: 'copy', run: () => text && copyRich(serialize(text).trim(), text.innerHTML) }])}
>
  {#snippet picture()}
    <Avatar {name} src={avatar} size={small ? 24 : 32} {status} />
  {/snippet}
  {#if continued}
    <time class="aside" {datetime}>{time}</time>
  {:else}
    <span class="pic">{#if hover}{@render hover(picture)}{:else}{@render picture()}{/if}</span>
  {/if}
  <div class="content">
    {#if !continued}
      <header class="head">
        {#if onname}
          <button type="button" class="who mention-author" data-hue={tone} title="Mention {name}" onclick={onname}>{name}</button>
        {:else}
          <span class="who" data-hue={tone}>{name}</span>
        {/if}
        <time class="time" {datetime}>{time}</time>
      </header>
    {/if}
    <div class="text" bind:this={text}>{@render children()}</div>
  </div>
</article>

<style>
  .mention-author {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    cursor: pointer;
  }

  .mention-author:hover {
    text-decoration: underline;
  }

  .message {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-5);
    /* --message-pad is the list's side padding: the row's hover runs edge to edge, the text keeps its place. */
    margin: 0 calc(-1 * var(--message-pad, var(--space-3)));
    padding: var(--space-2) var(--message-pad, var(--space-3));
  }

  /* A new group starts with air above it; a follow-up sits right under. */
  .message:not(.continued) {
    margin-top: var(--space-5);
  }

  .message:hover {
    background: var(--bg-dim);
  }

  /* The follow-up's time takes the picture's column, shown on hover only. */
  .aside {
    width: 32px;
    padding-top: 2px;
    color: transparent;
    font-size: var(--text-tiny);
    white-space: nowrap;
  }

  .message:hover .aside {
    color: var(--grey-dim);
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

  .marked,
  .marked:hover {
    background: var(--bg-purple);
    box-shadow: inset 2px 0 0 var(--purple);
  }

  .small {
    gap: var(--space-4);
    font-size: var(--text-small);
  }

  .small:not(.continued) {
    margin-top: var(--space-3);
  }

  .small .aside {
    width: 24px;
  }

  .small .time {
    font-size: var(--text-tiny);
  }

  .text {
    color: var(--fg);
    overflow-wrap: anywhere;
  }
</style>
