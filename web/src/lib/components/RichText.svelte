<script lang="ts">
import '../styles/markdown.css';
import { renderMarkdown } from './markdown.ts';
import { paintFaces } from './mention-chip.ts';
import { linkMentionsHtml } from './mention-html.ts';
import type { ChannelLink } from './channel-links.ts';
import type { Mentionable } from './mentionables.ts';

/**
 * Written text as a reader sees it: markdown, with every mention (a `{!@…!}` directive, `@Tony`, CLUB-28)
 * as a chip that sits on the text's baseline. Chat messages, comments, replies, descriptions.
 */
let {
  text,
  mentionables = [],
  channels = [],
  breaks = false,
}: {
  text: string;
  mentionables?: Mentionable[];
  /** Channels a #title in the text links to. */
  channels?: ChannelLink[];
  /** Keep single line breaks, as a chat message is typed. */
  breaks?: boolean;
} = $props();

const html = $derived(linkMentionsHtml(renderMarkdown(text, { breaks }), mentionables, channels));
</script>

<!-- Sanitized by renderMarkdown (DOMPurify); the chips are built from known mentions only. -->
<div
  class="markdown rich-text"
  {@attach (node) => {
    // Read so the faces are drawn again each time the text changes.
    if (html) paintFaces(node);
  }}
>
  {@html html}
</div>

<style>
  .rich-text {
    max-width: none;
    overflow-wrap: anywhere;
  }

  .rich-text > :global(:first-child) {
    margin-top: 0;
  }

  .rich-text > :global(:last-child) {
    margin-bottom: 0;
  }
</style>
