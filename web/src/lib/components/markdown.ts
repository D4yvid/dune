import createDOMPurify from 'dompurify';
import { marked } from 'marked';

/** Agent-written docs get plain markdown only: no styles, forms, frames or remote requests. */
const ALLOWED_TAGS = [
  'a',
  'blockquote',
  'br',
  'code',
  'del',
  'em',
  'h1',
  'h2',
  'h3',
  'h4',
  'h5',
  'h6',
  'hr',
  'img',
  'li',
  'ol',
  'p',
  'pre',
  'strong',
  'table',
  'tbody',
  'td',
  'th',
  'thead',
  'tr',
  'ul',
];

const ALLOWED_ATTR = ['href', 'src', 'alt', 'title', 'target', 'rel', 'align'];

/** A private instance, so the link hook never reaches other DOMPurify users. */
const purify = createDOMPurify(window);

const isRemote = (url: string) => /^[a-z][a-z\d+.-]*:|^\/\//i.test(url);

purify.addHook('afterSanitizeAttributes', (node) => {
  if (node.tagName === 'IMG' && isRemote(node.getAttribute('src') ?? '')) node.remove();

  const href = node.tagName === 'A' ? node.getAttribute('href') : null;

  // Links leave the app in a new tab without access back to it; in-page anchors stay.
  if (href === null || href.startsWith('#')) return;

  node.setAttribute('target', '_blank');
  node.setAttribute('rel', 'noopener noreferrer');
});

/** Markdown to HTML that is safe for `{@html}`. */
export function renderMarkdown(source: string): string {
  const html = marked.parse(source, { async: false, gfm: true });

  return purify.sanitize(html, { ALLOWED_TAGS, ALLOWED_ATTR });
}
