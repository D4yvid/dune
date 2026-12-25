import { linkMentions, type Mentionable } from './mentionables.ts';
import { mentionChip } from './mention-chip.ts';

const SKIP = new Set(['A', 'CODE', 'PRE']);

const skipped = (node: Node) => {
  for (let el = node.parentElement; el; el = el.parentElement)
    if (SKIP.has(el.tagName)) return true;

  return false;
};

/** Turns each mention in sanitized HTML into a chip; mentions inside code and links stay text. */
export function linkMentionsHtml(html: string, all: Mentionable[]): string {
  if (all.length === 0) return html;

  const box = document.createElement('template');
  box.innerHTML = html;
  const walker = document.createTreeWalker(box.content, NodeFilter.SHOW_TEXT);
  const texts: Text[] = [];

  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node instanceof Text && !skipped(node)) texts.push(node);
  }

  for (const text of texts) {
    const segments = linkMentions(text.data, all);
    const [only] = segments;

    if (segments.length === 1 && only && 'text' in only) continue;

    text.replaceWith(
      ...segments.map((s) =>
        'mention' in s ? mentionChip(s.mention) : document.createTextNode(s.text),
      ),
    );
  }

  return box.innerHTML;
}
