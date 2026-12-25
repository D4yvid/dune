<script lang="ts">
import type { WorkActivity } from '../../adapters/work-items.ts';
import type { RefLink } from '../../components/ref-links.ts';
import type { Agent } from '../../proto/index.ts';
import Avatar from '../../components/Avatar.svelte';
import ChatInput from '../../components/ChatInput.svelte';
import WorkComment from './WorkComment.svelte';
import { ago } from './work-tone.ts';

/** The item's activity as a timeline, oldest first: events as quiet lines, comments as cards holding their replies. */
let {
  activity,
  refs,
  agents,
  oncomment,
  onreact,
}: {
  activity: WorkActivity[];
  refs: RefLink[];
  agents: Agent[];
  oncomment: (body: string, replyTo?: string) => void;
  onreact: (commentId: string, reaction: string) => void;
} = $props();

const pictureOf = (name: string) => agents.find((a) => a.name === name)?.picture ?? null;
</script>

<section class="activity" aria-label="Activity">
  <h2>Activity</h2>
  <ol class="timeline">
    {#each activity as a (a.id)}
      <li class={a.kind}>
        <span class="mark"><Avatar name={a.who} src={pictureOf(a.who)} size={a.kind === 'event' ? 16 : 20} /></span>
        {#if a.kind === 'event'}
          <p class="line"><span class="name">{a.who}</span> {a.text} · {ago(a.at)}</p>
        {:else}
          <WorkComment comment={a} {refs} {pictureOf} onreply={(body) => oncomment(body, a.id)} onreact={(r) => onreact(a.id, r)} />
        {/if}
      </li>
    {/each}
    <li class="new">
      <ChatInput placeholder="Leave a comment…" onsend={(body) => oncomment(body)} />
    </li>
  </ol>
</section>

<style>
  h2 {
    margin: 0 0 var(--space-5);
    color: var(--fg-bright);
    font-size: inherit;
  }

  .timeline {
    position: relative;
    display: grid;
    gap: var(--space-5);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* The thread: one line through every avatar, from the first event to the comment box. */
  .timeline::before {
    position: absolute;
    top: var(--space-4);
    bottom: var(--space-6);
    left: 9px;
    width: 2px;
    background: var(--bg3);
    content: '';
  }

  li {
    position: relative;
    display: grid;
    grid-template-columns: 20px minmax(0, 1fr);
    gap: var(--space-5);
    align-items: start;
  }

  .mark {
    display: grid;
    place-items: center;
    width: 20px;
    min-height: 20px;
    background: var(--bg0);
  }

  .event {
    align-items: center;
  }

  .line {
    margin: 0;
    color: var(--grey);
  }

  .name {
    color: var(--fg);
  }

  .new {
    display: block;
    margin-top: var(--space-3);
    background: var(--bg0);
  }
</style>
