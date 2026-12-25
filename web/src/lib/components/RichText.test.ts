import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import type { Mentionable } from './mentionables.ts';
import RichText from './RichText.svelte';

const item: Mentionable = {
  kind: 'work',
  id: 'CLUB-30',
  label: 'CLUB-30',
  icon: 'git-pull-request',
  href: '/p/club-device/w/CLUB-30',
};

test('renders markdown and turns mentions into linked chips, but not inside code', () => {
  const { container } = render(RichText, {
    text: 'take it **after** CLUB-30, not `CLUB-30`',
    mentionables: [item],
  });

  expect(container.querySelector('strong')).toHaveTextContent('after');
  expect(screen.getByRole('link', { name: 'CLUB-30' })).toHaveAttribute(
    'href',
    '/p/club-device/w/CLUB-30',
  );

  expect(container.querySelector('code')).toHaveTextContent('CLUB-30');
  expect(container.querySelectorAll('.mention-ref')).toHaveLength(1);
});

test('an agent without a picture keeps its drawn face in the text', () => {
  const tony: Mentionable = { kind: 'agent', id: 'Tony', label: 'Tony', icon: 'robot' };
  const { container } = render(RichText, {
    text: 'ask {!@agent(name: "Tony")!}',
    mentionables: [tony],
  });

  expect(container.querySelector('canvas[data-face="Tony"]')).not.toBeNull();
});
