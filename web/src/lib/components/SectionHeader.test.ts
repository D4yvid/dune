import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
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

test('with open the header folds its section: a button that says whether it is expanded', async () => {
  render(SectionHeader, { open: true, children: text('CHANNELS') });
  const fold = screen.getByRole('button', { name: 'CHANNELS' });

  expect(fold).toHaveAttribute('aria-expanded', 'true');
  await userEvent.click(fold);
  expect(fold).toHaveAttribute('aria-expanded', 'false');
});

test('a linked header folds with its own chevron button', () => {
  render(SectionHeader, { href: '/p/x/d', open: false, children: text('DOCS') });

  expect(screen.getByRole('link', { name: 'DOCS' })).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Fold section' })).toHaveAttribute(
    'aria-expanded',
    'false',
  );
});
