import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import ChatInput from './ChatInput.svelte';

const setup = (props: Partial<{ busy: boolean }> = {}) => {
  const onsend = vi.fn();
  render(ChatInput, { placeholder: 'Ask anything…', onsend, ...props });

  return { onsend, field: screen.getByRole('textbox', { name: 'Message' }) };
};

test('Enter sends the trimmed text and clears', async () => {
  const user = userEvent.setup();
  const { onsend, field } = setup();

  await user.type(field, '  hello  {Enter}');

  expect(onsend).toHaveBeenCalledWith('hello', []);
  expect(field).toHaveValue('');
});

test('Shift+Enter adds a newline', async () => {
  const user = userEvent.setup();
  const { onsend, field } = setup();

  await user.type(field, 'a{Shift>}{Enter}{/Shift}b');

  expect(field).toHaveValue('a\nb');
  expect(onsend).not.toHaveBeenCalled();
});

test('Send shows only once there is something to send', async () => {
  const user = userEvent.setup();
  const { field } = setup();

  expect(screen.queryByRole('button', { name: 'Send' })).toBeNull();
  await user.type(field, '   ');
  expect(screen.queryByRole('button', { name: 'Send' })).toBeNull();
  await user.type(field, 'hi');
  expect(screen.getByRole('button', { name: 'Send' })).toBeInTheDocument();
});

test('busy blocks sending', async () => {
  const user = userEvent.setup();
  const { onsend, field } = setup({ busy: true });

  await user.type(field, 'hi{Enter}');
  expect(onsend).not.toHaveBeenCalled();
});

test('attached files show as removable chips and go out with the message', async () => {
  const user = userEvent.setup();
  const { onsend, field } = setup();
  const file = new File(['x'], 'notes.txt', { type: 'text/plain' });
  const picker = document.querySelector<HTMLInputElement>('input[type="file"][multiple]');

  if (!picker) throw new Error('no file input');

  expect(screen.getByRole('button', { name: 'Attach' })).toBeInTheDocument();
  await user.upload(picker, file);
  expect(screen.getByText('notes.txt')).toBeInTheDocument();
  await user.type(field, 'see file{Enter}');
  expect(onsend).toHaveBeenCalledWith('see file', [file]);
});
