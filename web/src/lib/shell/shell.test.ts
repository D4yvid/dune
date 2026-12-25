import { render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import AppShell from './AppShell.svelte';
import Rail from './Rail.svelte';

const box = (label: string) =>
  createRawSnippet(() => ({ render: () => `<section aria-label="${label}">${label}</section>` }));

const shell = (props: { narrow: boolean; pushed: boolean }) =>
  render(AppShell, {
    ...props,
    onback: () => {},
    rail: box('rail'),
    sidebar: box('sidebar'),
    children: box('center'),
  });

test('wide: rail, sidebar and center are all shown', () => {
  shell({ narrow: false, pushed: true });

  for (const name of ['rail', 'sidebar', 'center']) {
    expect(screen.getByRole('region', { name })).toBeInTheDocument();
  }
});

test('narrow and not pushed: rail and sidebar only', () => {
  shell({ narrow: true, pushed: false });

  expect(screen.getByRole('region', { name: 'rail' })).toBeInTheDocument();
  expect(screen.getByRole('region', { name: 'sidebar' })).toBeInTheDocument();
  expect(screen.queryByRole('region', { name: 'center' })).toBeNull();
});

test('narrow and pushed: the center is a level on top and the base stays mounted', () => {
  const { container } = shell({ narrow: true, pushed: true });

  expect(screen.getByRole('region', { name: 'center' })).toBeInTheDocument();
  expect(container.querySelector('[data-view-panel]')).not.toBeNull();
  // Covered, not unmounted: the sidebar keeps its scroll position for the way back.
  expect(container.querySelector('[data-view-level][aria-hidden="true"]')?.textContent).toContain(
    'sidebar',
  );
});

test('going from narrow to wide while pushed keeps the center visible', async () => {
  const view = shell({ narrow: true, pushed: true });
  await view.rerender({ narrow: false, pushed: true });

  expect(screen.getByRole('region', { name: 'center' })).toBeInTheDocument();
  expect(view.container.querySelector('[aria-hidden="true"]')).toBeNull();
});

const projects = [
  { id: 'club-device', name: 'club-device', icon: null, pending_for_owner: 1, agents_working: 0 },
  { id: 'dune', name: 'dune', icon: null, pending_for_owner: 0, agents_working: 2 },
];

test('the rail links Home, each project, New project and Settings, and marks the active one', () => {
  render(Rail, { projects, active: 'dune' });

  expect(screen.getByRole('link', { name: 'Home' })).toHaveAttribute('href', '/');
  expect(screen.getByRole('link', { name: 'club-device' })).toHaveAttribute(
    'href',
    '/p/club-device',
  );

  // The rail marks a section, so the page's own aria-current="page" stays unique.
  expect(screen.getByRole('link', { name: 'dune' })).toHaveAttribute('aria-current', 'true');
  expect(screen.getByRole('link', { name: 'New project' })).toHaveAttribute('href', '/new');
  expect(screen.getByRole('link', { name: 'Settings' })).toHaveAttribute('href', '/settings');
  expect(screen.getByRole('link', { name: 'Home' })).not.toHaveAttribute('aria-current');
});

const draftCenter = createRawSnippet(() => ({
  render: () => '<section aria-label="center"><textarea aria-label="draft"></textarea></section>',
}));

test('crossing the breakpoint keeps the same page mounted, draft included', async () => {
  const view = render(AppShell, {
    narrow: true,
    pushed: true,
    onback: () => {},
    rail: box('rail'),
    sidebar: box('sidebar'),
    children: draftCenter,
  });

  const field = screen.getByRole('textbox', { name: 'draft' });
  (field as HTMLTextAreaElement).value = 'half typed';

  await view.rerender({ narrow: false, pushed: true });
  expect(screen.getByRole('textbox', { name: 'draft' })).toBe(field);
  expect(view.container.querySelector('[aria-hidden="true"]')).toBeNull();

  await view.rerender({ narrow: true, pushed: true });
  expect(screen.getByRole('textbox', { name: 'draft' })).toBe(field);
  expect(field).toHaveValue('half typed');
});

test('Escape while typing in a pushed level does not go back', async () => {
  const onback = vi.fn();
  render(AppShell, {
    narrow: true,
    pushed: true,
    onback,
    rail: box('rail'),
    sidebar: box('sidebar'),
    children: draftCenter,
  });

  const field = screen.getByRole('textbox', { name: 'draft' });
  // Pushing moves focus into the level first; then the owner clicks the field.
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole('main')));
  field.focus();

  await userEvent.keyboard('{Escape}');
  expect(onback).not.toHaveBeenCalled();

  field.blur();
  await userEvent.keyboard('{Escape}');
  expect(onback).toHaveBeenCalledOnce();
});

test('narrow and not pushed: the sidebar is the main landmark', () => {
  shell({ narrow: true, pushed: false });

  expect(screen.getByRole('main')).toHaveTextContent('sidebar');
});

test('wide: the center is the only main landmark', () => {
  shell({ narrow: false, pushed: true });

  expect(screen.getAllByRole('main')).toHaveLength(1);
  expect(screen.getByRole('main')).toHaveTextContent('center');
});

test('pushing on a phone moves focus into the new level', async () => {
  const view = shell({ narrow: true, pushed: false });
  await view.rerender({ narrow: true, pushed: true });

  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole('main')));
});

test('wide with an aside shows it beside the center', () => {
  render(AppShell, {
    narrow: false,
    pushed: true,
    onback: () => {},
    rail: box('rail'),
    sidebar: box('sidebar'),
    aside: box('people'),
    children: box('center'),
  });

  for (const name of ['rail', 'sidebar', 'center', 'people']) {
    expect(screen.getByRole('region', { name })).toBeInTheDocument();
  }
  expect(screen.getByRole('complementary', { name: 'Team and machines' })).toBeInTheDocument();
});

test('narrow hides the aside', () => {
  render(AppShell, {
    narrow: true,
    pushed: true,
    onback: () => {},
    rail: box('rail'),
    sidebar: box('sidebar'),
    aside: box('people'),
    children: box('center'),
  });

  expect(screen.queryByRole('region', { name: 'people' })).toBeNull();
});
