<script lang="ts">
import '../styles/markdown.css';
import { renderMarkdown } from './markdown.ts';
import { linkMentionsHtml } from './mention-html.ts';
import type { Mentionable } from './mentionables.ts';

/**
 * Written text as a reader sees it: markdown, with every mention (`@Tony`, `@work:CLUB-28`, CLUB-28)
 * as a chip that sits on the text's baseline. Comments, replies, descriptions; the chat's next.
 */
let { text, mentionables = [] }: { text: string; mentionables?: Mentionable[] } = $props();

const html = $derived(linkMentionsHtml(renderMarkdown(text), mentionables));
</script>

<!-- Sanitized by renderMarkdown (DOMPurify); the chips are built from known mentions only. -->
<div class="markdown rich-text">{@html html}</div>

<style>
  .rich-text {
    max-width: none;
  }
</style>
