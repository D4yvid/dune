import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import OptionRow from './OptionRow.svelte';

const docker = {
  name: 'Docker',
  description: 'Build and run containers',
  logo: '/brands/tools/docker.svg',
};

test('shows a checkbox named after the item, its logo and its description', () => {
  render(OptionRow, { ...docker, checked: false });
  const box = screen.getByRole('checkbox', { name: 'Docker' });

  expect(box).toHaveAccessibleDescription('Build and run containers');
  expect(document.querySelector('img')).toHaveAttribute('src', '/brands/tools/docker.svg');
});

test('clicking anywhere on the row toggles it', async () => {
  const onchange = vi.fn();
  render(OptionRow, { ...docker, checked: false, onchange });

  await userEvent.click(screen.getByText('Build and run containers'));

  expect(onchange).toHaveBeenCalledWith(true);
});

test('an install under way fills the row behind it; a removal fills it red', async () => {
  const { container, rerender } = render(OptionRow, {
    name: 'Rust',
    description: 'cargo',
    progress: { value: 0.5, removing: false },
  });

  const fill = () => container.querySelector<HTMLElement>('.fill');

  expect(fill()?.style.transform).toBe('scaleX(0.5)');

  await rerender({ name: 'Rust', description: 'cargo', progress: { value: 0.25, removing: true } });
  expect(fill()).toHaveClass('removing');
});
