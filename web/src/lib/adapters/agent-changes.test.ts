import { expect, test } from 'vitest';
import { withAgentChanges } from './agent-changes.ts';
import { localStore } from './local-store.ts';
import { localWorkspace } from './workspace.ts';

test('a renamed agent shows its new name; a removed one is gone; a taken name is refused', () => {
  const store = localStore(null);
  const { workspace, admin } = withAgentChanges(localWorkspace(store), store);
  const names = () => workspace.agents('club-device').map((a) => a.name);

  expect(admin.rename('club-device', 'Tony', 'Pearl')).toBe('Pearl is taken in this project.');
  expect(admin.rename('club-device', 'Tony', 'Ares')).toBeNull();
  expect(names()).toContain('Ares');
  expect(names()).not.toContain('Tony');

  expect(admin.rename('club-device', 'Ares', 'Hermes')).toBeNull();
  expect(names()).toContain('Hermes');

  admin.remove('club-device', 'Hermes');
  expect(names()).not.toContain('Hermes');
});
