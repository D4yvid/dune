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
