import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import type { LoginFailure } from '../adapters/auth';
import LoginForm from './LoginForm.svelte';

function setup(result: LoginFailure | null = null) {
  const onsubmit = vi.fn(async (_password: string) => result);
  render(LoginForm, { onsubmit });

  return { onsubmit, user: userEvent.setup() };
}

test('shows the logo and the italic name above the card', () => {
  setup();

  expect(screen.getByRole('img', { name: 'dune' })).toBeInTheDocument();
  expect(screen.getByRole('heading', { name: 'Dune' })).toBeInTheDocument();
});

test('submits the typed password', async () => {
  const { onsubmit, user } = setup();

  await user.type(screen.getByLabelText('Password'), 'hunter2');
  await user.click(screen.getByRole('button', { name: 'Sign in' }));

  expect(onsubmit).toHaveBeenCalledWith('hunter2');
});

test('Enter in the field submits too', async () => {
  const { onsubmit, user } = setup();

  await user.type(screen.getByLabelText('Password'), 'hunter2{Enter}');

  expect(onsubmit).toHaveBeenCalledWith('hunter2');
});

test('an empty password is not sent', async () => {
  const { onsubmit, user } = setup();

  await user.click(screen.getByRole('button', { name: 'Sign in' }));

  expect(onsubmit).not.toHaveBeenCalled();
});

test.each([
  ['unauthorized', 'Wrong password.'],
  ['rate_limited', 'Too many attempts. Wait a minute and try again.'],
  ['offline', 'Cannot reach dune. Check that the server is running.'],
  ['internal', 'Something went wrong on the server. Try again.'],
] as const)('a %s failure explains itself and marks the field', async (code, message) => {
  const { user } = setup(code);
  const field = screen.getByLabelText('Password');

  await user.type(field, 'pw{Enter}');

  expect(await screen.findByRole('alert')).toHaveTextContent(message);
  expect(field).toHaveAttribute('aria-invalid', 'true');
});

test('the password field gets focus first', () => {
  setup();

  expect(screen.getByLabelText('Password')).toHaveFocus();
});

test('the error sits on the left of the "Forgot password" row', async () => {
  const { user } = setup('unauthorized');

  await user.type(screen.getByLabelText('Password'), 'pw{Enter}');
  const alert = await screen.findByRole('alert');
  const forgot = screen.getByRole('button', { name: 'Forgot password' });

  expect(alert.parentElement).toBe(forgot.parentElement);
  expect(alert.compareDocumentPosition(forgot) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test('every failed attempt shakes the field again', async () => {
  const animate = vi.fn();
  HTMLElement.prototype.animate = animate;
  const { user } = setup('unauthorized');
  const field = screen.getByLabelText('Password');

  await user.type(field, 'pw{Enter}');
  await user.type(field, '{Enter}');

  await vi.waitFor(() => expect(animate).toHaveBeenCalledTimes(2));
  expect(animate.mock.contexts[0]).toBe(field);
  Reflect.deleteProperty(HTMLElement.prototype, 'animate');
});

test('a success does not shake', async () => {
  const animate = vi.fn();
  HTMLElement.prototype.animate = animate;
  const { onsubmit, user } = setup(null);

  await user.type(screen.getByLabelText('Password'), 'pw{Enter}');

  await vi.waitFor(() => expect(onsubmit).toHaveBeenCalled());
  expect(animate).not.toHaveBeenCalled();
  Reflect.deleteProperty(HTMLElement.prototype, 'animate');
});

test('the reset help stays hidden until asked for', () => {
  setup();

  expect(screen.getByText('DUNE_SERVER_PASSWORD')).not.toBeVisible();
});

test('"Forgot password" reveals how to reset it with docker compose', async () => {
  const { user } = setup();

  const forgot = screen.getByRole('button', { name: 'Forgot password' });

  expect(forgot).toHaveAttribute('aria-expanded', 'false');
  await user.click(forgot);

  expect(forgot).toHaveAttribute('aria-expanded', 'true');

  expect(screen.getByText('DUNE_SERVER_PASSWORD')).toBeVisible();
  expect(screen.getByText(/owner set-password --stdin/)).toBeVisible();
});
