import DOMPurify from 'dompurify';
import { marked } from 'marked';

// Every link leaves the app in a new tab, without access back to it.
DOMPurify.addHook('afterSanitizeAttributes', (node) => {
  if (node.tagName !== 'A' || !node.hasAttribute('href')) return;

  node.setAttribute('target', '_blank');
  node.setAttribute('rel', 'noopener noreferrer');
});

/** Markdown to HTML that is safe for `{@html}`: scripts, handlers and script URLs are removed. */
export function renderMarkdown(source: string): string {
  const html = marked.parse(source, { async: false, gfm: true });

  return DOMPurify.sanitize(html, { ADD_ATTR: ['target'] });
}
