import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import StepFooter from './StepFooter.svelte';

function setup(step: number) {
  const handlers = { onback: vi.fn(), onskip: vi.fn(), oncontinue: vi.fn() };
  render(StepFooter, { step, total: 3, ...handlers });

  return handlers;
}

test('the first step has no Back', () => {
  setup(0);

  expect(screen.queryByRole('button', { name: 'Back' })).toBeNull();
  expect(screen.getByText('Step 1 of 3')).toBeInTheDocument();
});

test('Back, Skip and Continue call their handlers', async () => {
  const { onback, onskip, oncontinue } = setup(1);

  await userEvent.click(screen.getByRole('button', { name: 'Back' }));
  await userEvent.click(screen.getByRole('button', { name: 'Skip' }));
  await userEvent.click(screen.getByRole('button', { name: 'Continue' }));

  expect(onback).toHaveBeenCalledOnce();
  expect(onskip).toHaveBeenCalledOnce();
  expect(oncontinue).toHaveBeenCalledOnce();
});
