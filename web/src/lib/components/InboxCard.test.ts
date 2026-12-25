import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import InboxCard from './InboxCard.svelte';

test('is one link with title, summary and where, and no buttons', () => {
  render(InboxCard, {
    kind: 'deploy',
    title: 'Deploy to prod',
    summary: 'Reload nginx.',
    href: '/p/infra/c/infra-nginx',
    where: '#agents › nginx rate limit · infra',
  });

  const link = screen.getByRole('link', { name: /Deploy to prod/ });

  expect(link).toHaveAttribute('href', '/p/infra/c/infra-nginx');
  expect(link).toHaveAttribute('data-tone', 'red');
  expect(link).toHaveTextContent('Reload nginx.');
  expect(link).toHaveTextContent('#agents › nginx rate limit · infra');
  expect(screen.queryAllByRole('button')).toHaveLength(0);
});
