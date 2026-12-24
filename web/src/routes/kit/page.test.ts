import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import Page from './+page.svelte';

test('kit page has a heading and the foundation sections', () => {
  render(Page);

  expect(screen.getByRole('heading', { level: 1, name: /kit/ })).toBeInTheDocument();
  for (const title of [
    'Logo',
    'Type',
    'Icon',
    'Button',
    'Badge',
    'Card',
    'StatusSquare',
    'Avatar',
  ]) {
    expect(screen.getByRole('region', { name: title })).toBeInTheDocument();
  }
});

test('type specimen shows every face at every size, italic included', () => {
  render(Page);
  const type = screen.getByRole('region', { name: 'Type' });

  for (const size of ['16.5px', '14px', '11px']) {
    for (const face of ['regular', 'bold', 'italic']) {
      expect(type.querySelector(`[data-size="${size}"][data-face="${face}"]`)).not.toBeNull();
    }
  }
});
