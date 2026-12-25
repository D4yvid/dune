import { afterEach, expect, test, vi } from 'vitest';
import { catchTyping } from './catch-typing.ts';

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

test('a chat box takes focus and catches a key typed outside any field', () => {
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: query === '(hover: hover)',
    media: query,
  }));

  const box = document.createElement('div');
  const other = document.createElement('input');
  const write = vi.fn();

  box.contentEditable = 'true';
  box.tabIndex = 0;
  document.body.append(box, other);
  const stop = catchTyping(box, write);

  expect(document.activeElement).toBe(box);
  document.body.dispatchEvent(
    new KeyboardEvent('keydown', { key: 'h', bubbles: true, cancelable: true }),
  );

  other.dispatchEvent(new KeyboardEvent('keydown', { key: 'x', bubbles: true, cancelable: true }));
  document.body.dispatchEvent(
    new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true, cancelable: true }),
  );

  expect(write.mock.calls).toEqual([['h']]);
  stop?.();
});
