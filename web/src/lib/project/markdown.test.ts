import { expect, test } from 'vitest';
import { renderMarkdown } from './markdown';

test('renders headings and lists', () => {
  const html = renderMarkdown('# Plan\n\n- one\n- two\n');

  expect(html).toContain('<h1>Plan</h1>');
  expect(html).toContain('<li>one</li>');
});

test('strips script and event handlers', () => {
  const html = renderMarkdown(
    'hi <script>alert(1)</script><img src="x" onerror="alert(2)"> [x](javascript:alert(3))',
  );

  expect(html).not.toContain('<script');
  expect(html).not.toContain('onerror');
  expect(html).not.toContain('javascript:');
});

test('links open in a new tab with noopener', () => {
  const html = renderMarkdown('[docs](https://example.com)');

  expect(html).toContain('href="https://example.com"');
  expect(html).toContain('target="_blank"');
  expect(html).toContain('rel="noopener noreferrer"');
});

test('drops styles, forms and inline style attributes', () => {
  const html = renderMarkdown(
    '<style>body{display:none}</style><div style="position:fixed;inset:0">x</div>' +
      '<form action="https://evil.example"><input name="password"><button>Go</button></form>',
  );

  for (const bad of ['<style', 'style=', '<form', '<input', '<button'])
    expect(html).not.toContain(bad);
});

test('drops remote images, keeps local ones', () => {
  const html = renderMarkdown('![a](https://tracker.example/p.png) ![b](/files/b.png)');

  expect(html).not.toContain('tracker.example');
  expect(html).toContain('src="/files/b.png"');
});

test('in-page anchors stay in the page', () => {
  const html = renderMarkdown('[up](#plan)');

  expect(html).toContain('href="#plan"');
  expect(html).not.toContain('target=');
});

test('the sanitizer hook does not leak into the shared DOMPurify', async () => {
  renderMarkdown('[x](https://example.com)');
  const { default: DOMPurify } = await import('dompurify');

  expect(DOMPurify.sanitize('<a href="https://example.com">x</a>')).not.toContain('target=');
});
