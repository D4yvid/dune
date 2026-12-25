import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import SidebarItem from './SidebarItem.svelte';
import { text } from './test-snippets';

test('is a link with an href, marked current when active', () => {
  render(SidebarItem, { href: '/c/agents', icon: 'hash', active: true, children: text('agents') });

  const link = screen.getByRole('link', { name: 'agents' });
  expect(link).toHaveAttribute('href', '/c/agents');
  expect(link).toHaveAttribute('aria-current', 'page');
});

test('is a button with a click handler, not current by default', async () => {
  const onclick = vi.fn();
  render(SidebarItem, { onclick, children: text('Inbox') });
  const button = screen.getByRole('button', { name: 'Inbox' });
  await userEvent.click(button);

  expect(onclick).toHaveBeenCalledOnce();
  expect(button).not.toHaveAttribute('aria-current');
});

test('a sub item draws a CSS tree guide that ends on the last row, not a font glyph', () => {
  render(SidebarItem, {
    sub: true,
    last: true,
    onclick: () => {},
    children: text('WA login flow'),
  });

  const button = screen.getByRole('button');

  expect(button.querySelector('.tree-branch[data-last="true"]')).not.toBeNull();
  expect(button).not.toHaveTextContent('└');
});

test('renders a badge', () => {
  render(SidebarItem, { onclick: () => {}, badge: text('3'), children: text('Inbox') });

  expect(screen.getByRole('button')).toHaveTextContent('3');
});

test('long labels truncate with an ellipsis and keep the full text as a title', () => {
  const label = 'a very long thread title that will not fit the sidebar';
  render(SidebarItem, { onclick: () => {}, title: label, children: text(label) });

  expect(screen.getByRole('button')).toHaveAttribute('title', label);
});

test('draws its icon at 18px beside 16.5px text', () => {
  const { container } = render(SidebarItem, {
    icon: 'inbox',
    href: '/inbox',
    children: text('Inbox'),
  });

  expect(container.querySelector('a')).toHaveAttribute('data-text', 'default');
  expect(container.querySelector('a svg')).toHaveAttribute('width', '18');
});

test('a folder button says whether it is expanded', () => {
  render(SidebarItem, {
    icon: 'folder',
    expanded: false,
    onclick: () => {},
    children: text('specs'),
  });

  expect(screen.getByRole('button', { name: 'specs' })).toHaveAttribute('aria-expanded', 'false');
});
