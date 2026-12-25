import { expect, test } from 'vitest';
import { localStore } from './local-store';
import { localProjects } from './projects';

test('lists the sample projects once seeded', () => {
  const store = localStore(null);

  expect(
    localProjects(store)
      .list()
      .map((p) => p.name),
  ).toEqual(['club-device', 'dune', 'infra']);

  expect(localProjects(store).list()).toHaveLength(3);
});

test('the samples carry the rail signals from v9', () => {
  const [club, dune, infra] = localProjects(localStore(null)).list();

  expect(club).toMatchObject({ pending: 1, working: false });
  expect(dune).toMatchObject({ pending: 0, working: true });
  expect(infra).toMatchObject({ pending: 1, working: false });
});
