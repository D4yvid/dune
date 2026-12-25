import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import Logo from './Logo.svelte';

test('the color logo is the brand image', () => {
  render(Logo);
  const img = screen.getByRole('img', { name: 'dune' });

  expect(img.tagName).toBe('IMG');
  expect(img).toHaveAttribute('src', '/brand/dune.svg');
  expect(img).toHaveAttribute('width', '48');
});

test('the mono logo is an icon in the text color', () => {
  render(Logo, { variant: 'mono', size: 24 });
  const img = screen.getByRole('img', { name: 'dune' });

  expect(img.tagName.toLowerCase()).toBe('svg');
  expect(img).toHaveAttribute('width', '24');
});
