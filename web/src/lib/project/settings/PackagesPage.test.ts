import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { localStore } from '../../adapters/local-store.ts';
import { localProjectSettings } from '../../adapters/project-settings.ts';
import PackagesPage from './PackagesPage.svelte';

const settings = { ...localProjectSettings(localStore(null)).get('p'), packages: ['git'] };

test('checking a language puts all its attributes in the shell', async () => {
  const put = vi.fn();
  render(PackagesPage, { kind: 'language', s: settings, put });

  await userEvent.click(screen.getByRole('checkbox', { name: 'Rust' }));

  expect(put).toHaveBeenCalledWith('packages', expect.arrayContaining(['git', 'cargo', 'rustc']));
});

test('the search narrows the list; what is not in the shell is unchecked', async () => {
  render(PackagesPage, { kind: 'tool', s: settings, put: vi.fn() });

  await userEvent.type(screen.getByRole('searchbox'), 'ripgrep');

  expect(screen.getAllByRole('checkbox')).toHaveLength(1);
  expect(screen.getByRole('checkbox', { name: 'ripgrep' })).not.toBeChecked();
});
