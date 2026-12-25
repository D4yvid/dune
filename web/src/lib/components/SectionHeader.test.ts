import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import SectionHeader from './SectionHeader.svelte';
import { text } from './test-snippets';

test('renders its label and an optional trailing part', () => {
  render(SectionHeader, { children: text('CHANNELS'), trailing: text('3') });

  expect(screen.getByText('CHANNELS')).toBeInTheDocument();
  expect(screen.getByText('3')).toBeInTheDocument();
});
