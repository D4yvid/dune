<script lang="ts">
import '../../styles/markdown.css';
import type { WorkActivity } from '../../adapters/work-items.ts';
import type { Agent } from '../../proto/index.ts';
import Avatar from '../../components/Avatar.svelte';
import ChatInput from '../../components/ChatInput.svelte';
import Icon from '../../components/Icon.svelte';
import { renderMarkdown } from '../markdown.ts';

/** Linear's activity: events as quiet timeline lines, comments as cards with their replies and a reply box. */
let {
  activity,
  agents,
  oncomment,
}: {
  activity: WorkActivity[];
  agents: Agent[];
  oncomment: (body: string, replyTo?: string) => void;
} = $props();

const pictureOf = (name: string) => agents.find((a) => a.name === name)?.picture ?? null;
const ago = (at: number) => {
  const minutes = Math.max(1, Math.round((Date.now() - at) / 60_000));

  if (minutes < 60) return `${minutes}m ago`;

  const hours = Math.round(minutes / 60);

  return hours < 48 ? `${hours}h ago` : `${Math.round(hours / 24)}d ago`;
};
</script>

{#snippet said(who: string, at: number, body: string)}
  <div class="said">
    <p class="who"><Avatar name={who} src={pictureOf(who)} size={20} /><span class="name">{who}</span><span class="when">{ago(at)}</span></p>
    <!-- Sanitized by renderMarkdown (DOMPurify). -->
    <div class="markdown body">{@html renderMarkdown(body)}</div>
  </div>
{/snippet}

<section class="activity" aria-label="Activity">
  <h2>Activity</h2>
  <ol class="feed">
    {#each activity as a (a.id)}
      {#if a.kind === 'event'}
        <li class="event">
          <Avatar name={a.who} src={pictureOf(a.who)} size={16} />
          <span><span class="name">{a.who}</span> {a.text} · {ago(a.at)}</span>
        </li>
      {:else}
        <li class="comment">
          {@render said(a.who, a.at, a.body)}
          {#each a.replies as r, i (i)}<div class="reply">{@render said(r.who, r.at, r.body)}</div>{/each}
          <div class="reply-box"><ChatInput placeholder="Leave a reply…" onsend={(body) => oncomment(body, a.id)} /></div>
        </li>
      {/if}
    {/each}
  </ol>
  <div class="new"><Icon name="message" /><ChatInput placeholder="Leave a comment…" onsend={(body) => oncomment(body)} /></div>
</section>

<style>
  h2 {
    margin: 0 0 var(--space-5);
    color: var(--fg-bright);
    font-size: inherit;
  }

  .feed {
    display: grid;
    gap: var(--space-5);
    margin: 0 0 var(--space-6);
    padding: 0;
    list-style: none;
  }

  .event {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    padding-left: var(--space-5);
    color: var(--grey);
  }

  .name {
    color: var(--fg);
  }

  .comment {
    border: 1px solid var(--bg3);
    background: var(--bg0);
  }

  .said {
    padding: var(--space-5) var(--space-6);
  }

  .reply {
    border-top: 1px solid var(--bg3);
  }

  .who {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    margin: 0 0 var(--space-3);
  }

  .when {
    color: var(--grey);
  }

  .body {
    max-width: none;
  }

  .reply-box {
    padding: var(--space-3) var(--space-5);
    border-top: 1px solid var(--bg3);
  }

  .new {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--grey);
  }

  .new :global(> :last-child) {
    flex: 1;
  }
</style>
