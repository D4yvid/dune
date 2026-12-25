import { afterEach, expect, test } from 'vitest';
import { copyRich } from './context-actions.ts';
import { serialize } from './rich-text.ts';

afterEach(() => {
  Reflect.deleteProperty(document, 'execCommand');
});

test('a message copies whole: inline chips as tokens in its text, its markup as html', () => {
  const root = document.createElement('div');

  root.innerHTML =
    '<p><span>Ask </span><a data-token="@Tony">Tony</a><span> about </span><a data-token="@work:CLUB-28">CLUB-28</a></p>';

  const text = serialize(root);

  expect(text).toBe('Ask @Tony about @work:CLUB-28');

  const data = new Map<string, string>();

  // jsdom has no execCommand; this one fires the copy event a browser would.
  Object.defineProperty(document, 'execCommand', {
    configurable: true,
    value: () => {
      const event = new Event('copy', { cancelable: true });

      Object.defineProperty(event, 'clipboardData', {
        value: { setData: (k: string, v: string) => data.set(k, v) },
      });

      document.dispatchEvent(event);

      return true;
    },
  });

  copyRich(text, root.innerHTML);

  expect(data.get('text/plain')).toBe(text);
  expect(data.get('text/html')).toContain('data-token="@Tony"');
});
