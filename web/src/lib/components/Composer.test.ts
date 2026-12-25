import { fireEvent, render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { clubAgents } from '../adapters/workspace-seed';
import Composer from './Composer.svelte';
import type { Mentionable } from './mentionables.ts';

const mentionables: Mentionable[] = [
  ...clubAgents.map(
    (a): Mentionable => ({
      kind: 'agent',
      id: a.name,
      label: a.name,
      icon: 'user',
      picture: a.picture,
    }),
  ),
  {
    kind: 'work',
    id: 'CLUB-28',
    label: 'CLUB-28',
    detail: 'Outbox drains twice',
    icon: 'git-pull-request',
  },
  { kind: 'file', id: 'app/Outbox.kt', label: 'Outbox.kt', icon: 'file-text' },
];

const setup = (props: Partial<{ busy: boolean }> = {}) => {
  const onsend = vi.fn();
  const view = render(Composer, {
    mentionables,
    placeholder: 'Message # agents',
    onsend,
    ...props,
  });

  return { onsend, view, field: screen.getByRole('combobox', { name: 'Message' }) };
};

const names = () => screen.getAllByRole('option').map((o) => o.getAttribute('aria-label'));

test('typing @Pe lists Pearl and Pentest, and Enter inserts @Pearl', async () => {
  const { field } = setup();

  await userEvent.type(field, 'ask @Pe');
  expect(field).toHaveAttribute('aria-expanded', 'true');
  expect(names()).toEqual(['Pearl', 'Pentest']);
  expect(screen.getAllByRole('option')[0]).toHaveAttribute('aria-selected', 'true');
  await userEvent.keyboard('{Enter}');
  expect(field).toHaveValue('ask @Pearl ');
  expect(screen.queryByRole('listbox')).toBeNull();
});

test('@ cites more than agents: a work item goes in as @work:id', async () => {
  const { field } = setup();

  await userEvent.type(field, 'see @club');
  expect(names()).toEqual(['CLUB-28']);
  await userEvent.keyboard('{Enter}');
  expect(field).toHaveValue('see @work:CLUB-28 ');
});

test('arrows move the choice and Tab inserts it', async () => {
  const { field } = setup();

  await userEvent.type(field, '@Pe');
  await userEvent.keyboard('{ArrowDown}');
  expect(screen.getAllByRole('option')[1]).toHaveAttribute('aria-selected', 'true');
  expect(field.getAttribute('aria-activedescendant')).toBe(screen.getAllByRole('option')[1]?.id);
  await userEvent.keyboard('{Tab}');
  expect(field).toHaveValue('@Pentest ');
});

test('clicking an option inserts it', async () => {
  const { field } = setup();

  await userEvent.type(field, '@To');
  await userEvent.click(screen.getByRole('option', { name: 'Tony' }));
  expect(field).toHaveValue('@Tony ');
});

test('no match shows no list', async () => {
  const { field } = setup();

  await userEvent.type(field, '@zz');
  expect(screen.queryByRole('listbox')).toBeNull();
  expect(field).toHaveAttribute('aria-expanded', 'false');
});

test('Escape closes the list and does not bubble', async () => {
  const { field } = setup();
  const outside = vi.fn();
  window.addEventListener('keydown', outside);

  await userEvent.type(field, '@Pe');
  await fireEvent.keyDown(field, { key: 'Escape' });

  expect(screen.queryByRole('listbox')).toBeNull();
  expect(outside).not.toHaveBeenCalledWith(expect.objectContaining({ key: 'Escape' }));
  window.removeEventListener('keydown', outside);
});

test('Enter sends the trimmed markdown with its tokens and clears', async () => {
  const { field, onsend } = setup();

  await userEvent.type(field, '  hey @Tony');
  await userEvent.keyboard('{Escape}{Enter}');
  expect(onsend).toHaveBeenCalledWith('hey @Tony', []);
  expect(field).toHaveValue('');
});

test('Shift+Enter adds a newline', async () => {
  const { field, onsend } = setup();

  await userEvent.type(field, 'a{Shift>}{Enter}{/Shift}b');
  expect(field).toHaveValue('a\nb');
  expect(onsend).not.toHaveBeenCalled();
});

test('Send shows only once there is something to send, and busy blocks it', async () => {
  const { field, onsend } = setup({ busy: true });

  expect(screen.queryByRole('button', { name: 'Send' })).toBeNull();
  await userEvent.type(field, 'hi');
  expect(screen.getByRole('button', { name: 'Send' })).toBeInTheDocument();
  await userEvent.keyboard('{Enter}');
  expect(onsend).not.toHaveBeenCalled();
});

test('attached files show as chips and go out with the message', async () => {
  const { field, onsend } = setup();
  const file = new File(['x'], 'notes.txt', { type: 'text/plain' });
  const picker = document.querySelector<HTMLInputElement>('input[type="file"][multiple]');

  if (!picker) throw new Error('no file input');

  expect(screen.getByRole('button', { name: 'Attach' })).toBeInTheDocument();
  await userEvent.upload(picker, file);
  expect(screen.getByText('notes.txt')).toBeInTheDocument();
  await userEvent.type(field, 'see file{Enter}');
  expect(onsend).toHaveBeenCalledWith('see file', [file]);
});

test('focus with a prefill keeps a draft and puts the prefix before it', async () => {
  const { view, field } = setup();
  await userEvent.type(field, 'my draft');

  view.component.focus('Re: plan v2 — ');

  await vi.waitFor(() => expect(field).toHaveValue('Re: plan v2 — my draft'));
  expect(field).toHaveFocus();
});

test('moving the caret away from the @word closes the list, so Enter sends', async () => {
  const { field, onsend } = setup();

  await userEvent.type(field, '@Pe');
  await userEvent.keyboard('{Home}');
  expect(screen.queryByRole('listbox')).toBeNull();
  await userEvent.keyboard('{Enter}');
  expect(onsend).toHaveBeenCalledWith('@Pe', []);
});

test('the field is the borderless one that grows with its text', () => {
  const { field } = setup();

  expect(field).toHaveClass('grow');
});
