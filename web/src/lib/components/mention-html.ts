import { type ChannelLink, linkChannels } from './channel-links.ts';
import { linkMentions, linkShort, type Mentionable } from './mentionables.ts';
import { mentionChip } from './mention-chip.ts';

const SKIP = new Set(['A', 'CODE', 'PRE']);

const skipped = (node: Node) => {
  for (let el = node.parentElement; el; el = el.parentElement)
    if (SKIP.has(el.tagName)) return true;

  return false;
};

/** A channel named as #title, as a mention, so it becomes the same chip. */
const channelMention = (c: ChannelLink): Mentionable => ({
  kind: 'channel',
  id: c.title,
  label: c.title,
  icon: 'hash',
  href: c.href,
});

const nodesOf = (segments: ReturnType<typeof linkShort>): Node[] =>
  segments.map((s) => ('mention' in s ? mentionChip(s.mention) : document.createTextNode(s.text)));

/** One text's chips and text: #channels first, then the short mentions in what is left. */
function linkText(text: string, all: Mentionable[], channels: ChannelLink[]): Node[] {
  return linkChannels(text, channels).flatMap((segment) =>
    'channel' in segment
      ? [mentionChip(channelMention(segment.channel))]
      : nodesOf(linkShort(segment.text, all)),
  );
}

/** Each directive the markdown marked becomes its chip, or its text when it cites nothing known. */
function linkDirectives(root: DocumentFragment, all: Mentionable[]): void {
  for (const span of root.querySelectorAll('span[data-directive]'))
    span.replaceWith(...nodesOf(linkMentions(span.textContent, all)));
}

/** Turns each mention in sanitized HTML into a chip; mentions inside code and links stay text. */
export function linkMentionsHtml(
  html: string,
  all: Mentionable[],
  channels: ChannelLink[] = [],
): string {
  if (all.length === 0 && channels.length === 0) return html;

  const box = document.createElement('template');
  box.innerHTML = html;
  linkDirectives(box.content, all);
  const walker = document.createTreeWalker(box.content, NodeFilter.SHOW_TEXT);
  const texts: Text[] = [];

  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node instanceof Text && !skipped(node)) texts.push(node);
  }

  for (const text of texts) {
    const nodes = linkText(text.data, all, channels);
    const [only] = nodes;

    if (nodes.length === 1 && only instanceof Text && only.data === text.data) continue;

    text.replaceWith(...nodes);
  }

  return box.innerHTML;
}
