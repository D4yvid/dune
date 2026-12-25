import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import ChatInput from './ChatInput.svelte';

const agents = [
  { id: 'claude-code', name: 'Claude Code', logo: '/brands/agents/claude-code.svg' },
  { id: 'codex', name: 'Codex', logo: '/brands/agents/codex.svg' },
];

const setup = (props: Partial<{ busy: boolean; agents: typeof agents }> = {}) => {
  const onsend = vi.fn();
  render(ChatInput, {
    placeholder: 'Ask anything…',
    agents,
    agent: 'claude-code',
    onsend,
    ...props,
  });

  return { onsend, field: screen.getByRole('textbox', { name: 'Message' }) };
};

test('Enter sends the trimmed text with the chosen agent and clears', async () => {
  const user = userEvent.setup();
  const { onsend, field } = setup();

  await user.selectOptions(screen.getByRole('combobox', { name: 'Agent' }), 'codex');
  await user.type(field, '  hello  {Enter}');

  expect(onsend).toHaveBeenCalledWith('hello', 'codex');
  expect(field).toHaveValue('');
});

test('Shift+Enter adds a newline', async () => {
  const user = userEvent.setup();
  const { onsend, field } = setup();

  await user.type(field, 'a{Shift>}{Enter}{/Shift}b');

  expect(field).toHaveValue('a\nb');
  expect(onsend).not.toHaveBeenCalled();
});

test('whitespace is not sent', async () => {
  const user = userEvent.setup();
  const { onsend, field } = setup();

  await user.type(field, '   {Enter}');
  await user.click(screen.getByRole('button', { name: 'Send' }));

  expect(onsend).not.toHaveBeenCalled();
});

test('busy disables Send and Enter', async () => {
  const user = userEvent.setup();
  const { onsend, field } = setup({ busy: true });

  expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled();
  await user.type(field, 'hi{Enter}');
  expect(onsend).not.toHaveBeenCalled();
});

test('the agent select appears only with more than one agent', () => {
  setup({ agents: agents.slice(0, 1) });

  expect(screen.queryByRole('combobox', { name: 'Agent' })).toBeNull();
});
