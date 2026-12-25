import createDOMPurify from 'dompurify';
import { marked } from 'marked';
import { parseDirectives } from './directives.ts';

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
  'span',
  'strong',
  'table',
  'tbody',
  'td',
  'th',
  'thead',
  'tr',
  'ul',
];

const ALLOWED_ATTR = ['href', 'src', 'alt', 'title', 'target', 'rel', 'align', 'data-directive'];

const escapeHtml = (text: string) =>
  text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');

/**
 * dune directives (DESIGN §11.9) in prose come out whole, marked, for the chips to find; marked
 * never reaches them in code, and an escaped one (`\{!`) is plain text by then.
 */
marked.use({
  extensions: [
    {
      name: 'directive',
      level: 'inline',
      start: (src: string) => {
        const at = src.indexOf('{!@');

        return at < 0 ? undefined : at;
      },
      tokenizer(src: string) {
        if (!src.startsWith('{!@')) return undefined;

        const [first] = parseDirectives(src);

        return first && 'directive' in first ? { type: 'directive', raw: first.raw } : undefined;
      },
      renderer: (token) => `<span data-directive="">${escapeHtml(token.raw)}</span>`,
    },
  ],
});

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

/** Markdown to HTML that is safe for `{@html}`; `breaks` keeps single line breaks, as chat does. */
export function renderMarkdown(source: string, { breaks = false } = {}): string {
  const html = marked.parse(source, { async: false, gfm: true, breaks });

  return purify.sanitize(html, { ALLOWED_TAGS, ALLOWED_ATTR });
}
