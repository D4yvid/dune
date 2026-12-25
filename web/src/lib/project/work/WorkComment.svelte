<script lang="ts">
import '../../styles/markdown.css';
import { Popover } from 'bits-ui';
import { REACTIONS, type WorkActivity } from '../../adapters/work-items.ts';
import Avatar from '../../components/Avatar.svelte';
import ChatInput from '../../components/ChatInput.svelte';
import type { RefLink } from '../../components/ref-links.ts';
import Icon from '../../components/Icon.svelte';
import type { IconName } from '../../icons/paths.ts';
import { renderMarkdown } from '../markdown.ts';
import { linkWorkRefs } from './work-refs.ts';
import { ago } from './work-tone.ts';

type Comment = Extract<WorkActivity, { kind: 'comment' }>;

/** A comment card: the message, its replies in the same card, its reactions, and Reply / React actions. */
let {
  comment,
  refs,
  pictureOf,
  onreply,
  onreact,
}: {
  comment: Comment;
  refs: RefLink[];
  pictureOf: (name: string) => string | null;
  onreply: (body: string) => void;
  onreact: (reaction: string) => void;
} = $props();

let replying = $state(false);
let picking = $state(false);
const reacted = $derived(
  Object.entries(comment.reactions ?? {}).filter(([, who]) => who.length > 0),
);
const pick = (reaction: string) => {
  onreact(reaction);
  picking = false;
};
</script>

{#snippet said(who: string, at: number, body: string)}
  <p class="who"><span class="name">{who}</span><span class="when">{ago(at)}</span></p>
  <!-- Sanitized by renderMarkdown (DOMPurify). -->
  <div class="markdown body">{@html linkWorkRefs(renderMarkdown(body), refs)}</div>
{/snippet}

<article class="card">
  <div class="message">{@render said(comment.who, comment.at, comment.body)}</div>

  <div class="actions">
    {#each reacted as [reaction, who] (reaction)}
      <button
        type="button"
        class="reaction"
        aria-pressed={who.includes('you')}
        title={who.join(', ')}
        onclick={() => onreact(reaction)}><Icon name={reaction as IconName} />{who.length}</button
      >
    {/each}
    <button type="button" class="small-action" aria-expanded={replying} onclick={() => (replying = !replying)}>
      <Icon name="message-reply" />Reply
    </button>
    <Popover.Root bind:open={picking}>
      <Popover.Trigger class="small-action"><Icon name="smile" />React</Popover.Trigger>
      <Popover.Portal>
        <Popover.Content class="reaction-picker" sideOffset={4} align="start">
          {#each REACTIONS as reaction (reaction)}
            <button type="button" aria-label={reaction.replace('-', ' ')} onclick={() => pick(reaction)}><Icon name={reaction} /></button>
          {/each}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  </div>

  {#if comment.replies.length || replying}
    <ol class="replies">
      {#each comment.replies as r, i (i)}
        <li>
          <span class="mark"><Avatar name={r.who} src={pictureOf(r.who)} size={16} /></span>
          <div>{@render said(r.who, r.at, r.body)}</div>
        </li>
      {/each}
      {#if replying}
        <li>
          <span class="mark"><Avatar name="you" size={16} /></span>
          <ChatInput placeholder="Leave a reply…" onsend={(body) => onreply(body)} />
        </li>
      {/if}
    </ol>
  {/if}
</article>

<style>
  .card {
    background: var(--bg-dim);
  }

  .message {
    padding: var(--space-5) var(--space-6) var(--space-3);
  }

  .who {
    display: flex;
    gap: var(--space-4);
    margin: 0 0 var(--space-3);
  }

  .name {
    color: var(--fg-bright);
  }

  .when {
    color: var(--grey);
  }

  .body {
    max-width: none;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: 0 var(--space-6) var(--space-5);
  }

  .actions :global(.small-action),
  .reaction {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    height: 24px;
    padding: 0 var(--space-4);
    border: 1px solid var(--bg3);
    background: none;
    color: var(--grey);
    font: inherit;
    cursor: pointer;
  }

  .actions :global(.small-action:hover),
  .reaction:hover {
    border-color: var(--purple);
    color: var(--fg-bright);
  }

  .reaction[aria-pressed='true'] {
    border-color: var(--purple);
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  /* The replies: a small timeline inside the card. */
  .replies {
    position: relative;
    display: grid;
    gap: var(--space-5);
    margin: 0;
    padding: var(--space-5) var(--space-6);
    border-top: 1px solid var(--bg1);
    list-style: none;
  }

  .replies::before {
    position: absolute;
    top: calc(var(--space-5) + 8px);
    bottom: calc(var(--space-5) + 8px);
    left: calc(var(--space-6) + 7px);
    width: 2px;
    background: var(--bg3);
    content: '';
  }

  .replies li {
    position: relative;
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr);
    gap: var(--space-4);
  }

  .mark {
    display: grid;
    place-items: center;
    height: 16px;
    background: var(--bg-dim);
  }

  :global(.reaction-picker) {
    z-index: 30;
    display: flex;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--bg3);
    background: var(--bg0);
  }

  :global(.reaction-picker button) {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border: 0;
    background: none;
    color: var(--fg);
    cursor: pointer;
  }

  :global(.reaction-picker button:hover) {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }
</style>
