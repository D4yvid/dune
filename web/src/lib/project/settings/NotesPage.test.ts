import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import NotesPage from './NotesPage.svelte';

test("an agent's memories: this project's and every project's, added and deleted here", async () => {
  render(NotesPage, { projectId: 'club-device', agent: 'Tony', kind: 'memory' });

  expect(screen.getByText(/adb over Wi-Fi drops/)).toBeInTheDocument();
  expect(screen.getByText(/small commits/)).toBeInTheDocument();

  await userEvent.type(
    screen.getByRole('textbox', { name: 'New memory' }),
    'The emulator needs 4 GB.',
  );

  await userEvent.click(screen.getByRole('button', { name: 'Add memory' }));
  expect(screen.getByText('The emulator needs 4 GB.')).toBeInTheDocument();

  const before = screen.getAllByRole('button', { name: 'Delete' }).length;
  const [first] = screen.getAllByRole('button', { name: 'Delete' });
  await userEvent.click(first ?? document.body);
  expect(screen.getAllByRole('button', { name: 'Delete' })).toHaveLength(before - 1);
});
