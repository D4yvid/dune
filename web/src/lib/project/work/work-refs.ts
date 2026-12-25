import { type RefLink, linkRefs } from '../../components/ref-links.ts';
import { iconPaths } from '../../icons/paths.ts';

const SKIP = new Set(['A', 'CODE', 'PRE']);

const chip = (ref: RefLink) => {
  const a = document.createElement('a');
  a.className = 'mention-ref';
  a.href = ref.href;
  a.title = ref.title;
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('fill', 'currentColor');
  svg.setAttribute('aria-hidden', 'true');
  svg.innerHTML = iconPaths['git-pull-request'];
  const name = document.createElement('span');
  name.textContent = ref.id;
  a.append(svg, name);

  return a;
};

const skipped = (node: Node) => {
  for (let el = node.parentElement; el; el = el.parentElement)
    if (SKIP.has(el.tagName)) return true;

  return false;
};

/** Turns each cited work item id in sanitized HTML into a mention chip; ids in code and links stay. */
export function linkWorkRefs(html: string, refs: RefLink[]): string {
  if (refs.length === 0) return html;

  const box = document.createElement('template');
  box.innerHTML = html;
  const walker = document.createTreeWalker(box.content, NodeFilter.SHOW_TEXT);
  const texts: Text[] = [];

  for (let node = walker.nextNode(); node; node = walker.nextNode())
    if (!skipped(node)) texts.push(node as Text);

  for (const text of texts) {
    const segments = linkRefs(text.data, refs);

    const [only] = segments;

    if (segments.length === 1 && only && 'text' in only) continue;

    text.replaceWith(
      ...segments.map((s) => ('ref' in s ? chip(s.ref) : document.createTextNode(s.text))),
    );
  }

  return box.innerHTML;
}
