<script lang="ts">
import type { IconName } from '../icons/paths.ts';
import type { InboxKind } from '../proto/InboxKind.ts';
import Icon from './Icon.svelte';

let {
  kind,
  title,
  summary,
  href,
  where,
}: { kind: InboxKind; title: string; summary: string; href: string; where: string } = $props();

const TONES: Record<InboxKind, 'warn' | 'red' | 'blue'> = {
  plan: 'warn',
  question: 'warn',
  deploy: 'red',
  permission: 'red',
  merge: 'blue',
};
const ICONS: Record<InboxKind, IconName> = {
  plan: 'file-text',
  question: 'message',
  deploy: 'upload',
  permission: 'shield',
  merge: 'git-merge',
};
</script>

<!-- One link to the conversation: the decision happens there, never in the inbox (DESIGN §5). -->
<a class="card" data-tone={TONES[kind]} {href}>
  <span class="title"><Icon name={ICONS[kind]} /> {title}</span>
  <span class="summary">{summary}</span>
  <span class="where"><Icon name="corner-down-right" /> {where}</span>
</a>

<style>
  .card {
    display: grid;
    gap: var(--space-2);
    max-width: 620px;
    padding: var(--space-5) var(--space-6);
    border-left: var(--accent-w) solid var(--bg3);
    background: var(--bg0);
    color: var(--fg);
    text-decoration: none;
  }

  .card:hover {
    background: var(--bg1);
  }

  .card[data-tone='warn'] {
    border-left-color: var(--yellow);
  }

  .card[data-tone='red'] {
    border-left-color: var(--red);
  }

  .card[data-tone='blue'] {
    border-left-color: var(--blue);
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--fg-bright);
  }

  .card[data-tone='warn'] .title :global(svg) {
    color: var(--yellow);
  }

  .card[data-tone='red'] .title :global(svg) {
    color: var(--red);
  }

  .card[data-tone='blue'] .title :global(svg) {
    color: var(--blue);
  }

  .where {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--grey);
    font-size: var(--text-small);
  }

  .card:hover .where {
    color: var(--fg-bright);
  }
</style>
