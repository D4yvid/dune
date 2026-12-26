import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import SettingsHeader from './SettingsHeader.svelte';

test('the name turns into a field; the check saves, an error keeps it open, X discards', async () => {
  const onrename = vi.fn((next: string) =>
    next === 'Pearl' ? 'Pearl is taken in this project.' : null,
  );

  render(SettingsHeader, { name: 'Tony', onrename });

  await userEvent.click(screen.getByRole('button', { name: 'Rename Tony' }));
  const field = screen.getByRole('textbox', { name: 'Name' });
  await userEvent.clear(field);
  await userEvent.type(field, 'Pearl');
  await userEvent.click(screen.getByRole('button', { name: 'Save the name' }));
  expect(screen.getByRole('alert')).toHaveTextContent('Pearl is taken');

  await userEvent.clear(field);
  await userEvent.type(field, 'Ares');
  await userEvent.click(screen.getByRole('button', { name: 'Save the name' }));
  expect(onrename).toHaveBeenLastCalledWith('Ares');
  expect(screen.queryByRole('textbox')).toBeNull();

  await userEvent.click(screen.getByRole('button', { name: 'Rename Tony' }));
  await userEvent.click(screen.getByRole('button', { name: 'Discard' }));
  expect(screen.queryByRole('textbox')).toBeNull();
});
