import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import Badge from './Badge.svelte';
import { text } from './test-snippets';

test('shows its content with the default tone', () => {
  render(Badge, { children: text('3') });

  expect(screen.getByText('3').closest('.badge')).toHaveAttribute('data-tone', 'default');
});

test.each(['warn', 'red'] as const)('takes the %s tone', (tone) => {
  render(Badge, { tone, children: text('plan') });

  expect(screen.getByText('plan').closest('.badge')).toHaveAttribute('data-tone', tone);
});
