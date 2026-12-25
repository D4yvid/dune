<script lang="ts">
import '../../styles/markdown.css';
import { Popover } from 'bits-ui';
import { REACTIONS, type WorkActivity } from '../../adapters/work-items.ts';
import Avatar from '../../components/Avatar.svelte';
import Composer from '../../components/Composer.svelte';
import Icon from '../../components/Icon.svelte';
import type { Mentionable } from '../../components/mentionables.ts';
import type { IconName } from '../../icons/paths.ts';
import { renderMarkdown } from '../markdown.ts';
import { linkMentionsHtml } from '../mention-html.ts';
import { ago } from './work-tone.ts';

type Comment = Extract<WorkActivity, { kind: 'comment' }>;

/** A comment card: the message and its replies in one card, each in markdown with mentions, reactions and actions. */
let {
  comment,
  mentionables,
  pictureOf,
  onreply,
  onreact,
}: {
  comment: Comment;
  mentionables: Mentionable[];
  pictureOf: (name: string) => string | null;
  onreply: (body: string) => void;
  /** A reaction on the comment or one of its replies, by id. */
  onreact: (id: string, reaction: string) => void;
} = $props();

let replying = $state(false);
let picking = $state<string | null>(null);

const reacted = (reactions: Record<string, string[]> | undefined) =>
  Object.entries(reactions ?? {}).filter(([, who]) => who.length > 0);
const pick = (id: string, reaction: string) => {
  onreact(id, reaction);
  picking = null;
};
</script>

{#snippet said(who: string, at: number, body: string)}
  <p class="who"><span class="name">{who}</span><span class="when">{ago(at)}</span></p>
  <!-- Sanitized by renderMarkdown (DOMPurify); the chips are built from known mentions. -->
  <div class="markdown body">{@html linkMentionsHtml(renderMarkdown(body), mentionables)}</div>
{/snippet}

{#snippet actions(id: string, reactions: Record<string, string[]> | undefined)}
  <div class="actions">
    {#each reacted(reactions) as [reaction, who] (reaction)}
      <button
        type="button"
        class="reaction"
        aria-pressed={who.includes('you')}
        title={who.join(', ')}
        onclick={() => onreact(id, reaction)}><Icon name={reaction as IconName} />{who.length}</button
      >
    {/each}
    <button type="button" class="small-action" aria-expanded={replying} onclick={() => (replying = !replying)}>
      <Icon name="message-reply" />Reply
    </button>
    <Popover.Root open={picking === id} onOpenChange={(open) => (picking = open ? id : null)}>
      <Popover.Trigger class="small-action"><Icon name="smile" />React</Popover.Trigger>
      <Popover.Portal>
        <Popover.Content class="reaction-picker" sideOffset={4} align="start">
          {#each REACTIONS as reaction (reaction)}
            <button type="button" aria-label={reaction.replace('-', ' ')} onclick={() => pick(id, reaction)}
              ><Icon name={reaction} /></button
            >
          {/each}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  </div>
{/snippet}

<article class="card">
  <div class="message">
    {@render said(comment.who, comment.at, comment.body)}
    {@render actions(comment.id, comment.reactions)}
  </div>

  {#if comment.replies.length || replying}
    <ol class="replies">
      {#each comment.replies as r (r.id)}
        <li>
          <span class="mark"><Avatar name={r.who} src={pictureOf(r.who)} size={16} /></span>
          <div>
            {@render said(r.who, r.at, r.body)}
            {@render actions(r.id, r.reactions)}
          </div>
        </li>
      {/each}
      {#if replying}
        <li>
          <span class="mark"><Avatar name="you" size={16} /></span>
          <Composer placeholder="Leave a reply…" {mentionables} onsend={(body) => onreply(body)} />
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
    padding: var(--space-5) var(--space-6);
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
    margin-top: var(--space-4);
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
