import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';
import AddMachine from './AddMachine.svelte';

afterEach(() => vi.useRealTimers());

test('New node: the join command, the network note, then the node asking to join and approved', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  render(AddMachine);

  await user.click(screen.getByRole('button', { name: /New node/ }));
  expect(screen.getByText(/curl -fsSL/)).toBeInTheDocument();
  expect(screen.getByText(/needs to reach this machine over the network/)).toBeInTheDocument();
  expect(screen.getByText(/Waiting for the node/)).toBeInTheDocument();

  await vi.advanceTimersByTimeAsync(6000);
  await user.click(await screen.findByRole('button', { name: 'Let it join' }));
  expect(screen.getByText('mac-studio is part of dune now')).toBeInTheDocument();
});

test('SSH only: a key pair or a password, and a connection that is tested before it is added', async () => {
  render(AddMachine);

  await userEvent.click(screen.getByRole('button', { name: /SSH only/ }));
  expect(screen.getByText(/Only dune's server opens SSH connections/)).toBeInTheDocument();
  expect(screen.getByText('Private key')).toBeInTheDocument();

  await userEvent.click(screen.getByRole('button', { name: /Add machine/ }));
  expect(screen.getByRole('status')).toHaveTextContent('Give the host.');

  await userEvent.click(screen.getByRole('radio', { name: 'Password' }));
  expect(screen.queryByText('Private key')).toBeNull();
  await userEvent.type(screen.getByRole('textbox', { name: 'Host' }), 'prod.example');
  await userEvent.click(screen.getByRole('button', { name: /Add machine/ }));
  expect(screen.getByText('prod.example is part of dune now')).toBeInTheDocument();
});
