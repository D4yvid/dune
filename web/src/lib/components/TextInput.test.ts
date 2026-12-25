import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import TextInput from './TextInput.svelte';

test('is named by its label and shows the placeholder', () => {
  render(TextInput, { label: 'Password', placeholder: 'Enter your password' });
  const input = screen.getByLabelText('Password');

  expect(input).toHaveAttribute('placeholder', 'Enter your password');
  expect(input).toHaveAttribute('type', 'text');
});

test('passes input attributes through, such as type and autocomplete', () => {
  render(TextInput, { label: 'Password', type: 'password', autocomplete: 'current-password' });
  const input = screen.getByLabelText('Password');

  expect(input).toHaveAttribute('type', 'password');
  expect(input).toHaveAttribute('autocomplete', 'current-password');
});

test('takes typed text', async () => {
  render(TextInput, { label: 'Name' });
  const input = screen.getByLabelText('Name');

  await userEvent.type(input, 'dune');

  expect(input).toHaveValue('dune');
});

test('an invalid field says so and points at its message', () => {
  render(TextInput, { label: 'Password', invalid: true, describedby: 'err' });
  const input = screen.getByLabelText('Password');

  expect(input).toHaveAttribute('aria-invalid', 'true');
  expect(input).toHaveAttribute('aria-describedby', 'err');
});
