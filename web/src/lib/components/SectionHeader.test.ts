import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import SectionHeader from './SectionHeader.svelte';
import { text } from './test-snippets';

test('renders its label and an optional trailing part', () => {
  render(SectionHeader, { children: text('CHANNELS'), trailing: text('3') });

  expect(screen.getByText('CHANNELS')).toBeInTheDocument();
  expect(screen.getByText('3')).toBeInTheDocument();
});

test('with an href the header is a link to its section', () => {
  render(SectionHeader, { href: '/p/x/d', children: text('DOCS') });

  expect(screen.getByRole('link', { name: 'DOCS' })).toHaveAttribute('href', '/p/x/d');
});
