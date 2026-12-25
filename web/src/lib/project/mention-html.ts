import { type Mentionable, linkMentions } from '../components/mentionables.ts';
import { iconPaths } from '../icons/paths.ts';

const SKIP = new Set(['A', 'CODE', 'PRE']);

const face = (m: Mentionable) => {
  if (m.picture) {
    const img = document.createElement('img');
    img.src = m.picture;
    img.alt = '';

    return img;
  }

  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('fill', 'currentColor');
  svg.setAttribute('aria-hidden', 'true');
  svg.innerHTML = iconPaths[m.icon];

  return svg;
};

const chip = (m: Mentionable) => {
  const el = document.createElement(m.href ? 'a' : 'span');
  el.className = 'mention-ref';
  el.title = m.detail ? `${m.label} · ${m.detail}` : m.label;

  if (el instanceof HTMLAnchorElement && m.href) el.href = m.href;

  const name = document.createElement('span');
  name.textContent = m.label;
  el.append(face(m), name);

  return el;
};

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
      ...segments.map((s) => ('mention' in s ? chip(s.mention) : document.createTextNode(s.text))),
    );
  }

  return box.innerHTML;
}
