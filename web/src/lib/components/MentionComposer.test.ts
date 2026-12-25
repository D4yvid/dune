import { fireEvent, render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { clubAgents } from '../adapters/workspace-seed';
import MentionComposer from './MentionComposer.svelte';

const setup = () => {
  const onsend = vi.fn();
  const view = render(MentionComposer, {
    agents: clubAgents,
    placeholder: 'Message # agents',
    onsend,
  });

  return { onsend, view, field: screen.getByRole('combobox', { name: 'Message' }) };
};

test('typing @Pe lists Pearl and Pentest, and Enter inserts @Pearl', async () => {
  const { field } = setup();

  await userEvent.type(field, 'ask @Pe');
  const options = screen.getAllByRole('option');

  expect(field).toHaveAttribute('aria-expanded', 'true');
  expect(options.map((o) => o.textContent?.trim())).toEqual(['Pearl', 'Pentest']);
  expect(options[0]).toHaveAttribute('aria-selected', 'true');
  await userEvent.keyboard('{Enter}');
  expect(field).toHaveValue('ask @Pearl ');
  expect(screen.queryByRole('listbox')).toBeNull();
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

test('sending passes parts with the mention and clears the field', async () => {
  const { field, onsend } = setup();

  await userEvent.type(field, 'hey @Tony');
  await userEvent.keyboard('{Escape}{Enter}');

  expect(onsend).toHaveBeenCalledWith([
    { kind: 'text', text: 'hey ' },
    { kind: 'mention', agent: 'Tony' },
  ]);

  expect(field).toHaveValue('');
});

test('focus with a prefill puts the text in and focuses the field', async () => {
  const { view, field } = setup();

  view.component.focus('Re: plan v2 — ');

  await vi.waitFor(() => expect(field).toHaveFocus());
  expect(field).toHaveValue('Re: plan v2 — ');
});

test('focus with a prefill keeps a draft and puts the prefix before it', async () => {
  const { view, field } = setup();
  await userEvent.type(field, 'my draft');

  view.component.focus('Re: plan v2 — ');

  await vi.waitFor(() => expect(field).toHaveValue('Re: plan v2 — my draft'));
});

test('moving the caret away from the @word closes the list, so Enter sends', async () => {
  const { field, onsend } = setup();

  await userEvent.type(field, '@Pe');
  await userEvent.keyboard('{Home}');
  expect(screen.queryByRole('listbox')).toBeNull();
  await userEvent.keyboard('{Enter}');

  expect(onsend).toHaveBeenCalledWith([{ kind: 'text', text: '@Pe' }]);
});
