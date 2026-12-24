import { afterEach, expect, test } from 'vitest';
import { attachFocusRing } from './focus-ring';

const root = document.documentElement;
let detach = () => {};

afterEach(() => {
  detach();
  root.removeAttribute('data-focus-ring');
});

test('Tab turns the focus ring on', () => {
  detach = attachFocusRing();

  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab' }));

  expect(root).toHaveAttribute('data-focus-ring');
});

test('other keys, like typing in a field, leave it off', () => {
  detach = attachFocusRing();

  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'a' }));
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));

  expect(root).not.toHaveAttribute('data-focus-ring');
});

test('a pointer press turns it off again', () => {
  detach = attachFocusRing();
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab' }));

  document.dispatchEvent(new Event('pointerdown'));

  expect(root).not.toHaveAttribute('data-focus-ring');
});

test('detaching stops listening and clears the ring', () => {
  detach = attachFocusRing();
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab' }));

  detach();
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab' }));

  expect(root).not.toHaveAttribute('data-focus-ring');
});
