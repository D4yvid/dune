import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import Checkbox from './Checkbox.svelte';

test('is a native checkbox named by its label', () => {
  render(Checkbox, { label: 'Docker', checked: true });

  expect(screen.getByRole('checkbox', { name: 'Docker' })).toBeChecked();
});

test('toggles and reports the new value', async () => {
  const onchange = vi.fn();
  render(Checkbox, { label: 'Docker', checked: false, onchange });

  await userEvent.click(screen.getByRole('checkbox'));

  expect(onchange).toHaveBeenCalledWith(true);
  expect(screen.getByRole('checkbox')).toBeChecked();
});
