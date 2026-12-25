import { expect, test } from 'vitest';
import { clubAgents } from './workspace-seed.ts';
import { localAgentSessions } from './agent-sessions.ts';
import { localStore } from './local-store.ts';

const tony = clubAgents.find((a) => a.name === 'Tony');
const owen = clubAgents.find((a) => a.name === 'Owen');

test('a working agent has a transcript that ends in what it is doing now', () => {
  const sessions = localAgentSessions(localStore(null));
  const steps = tony ? sessions.steps(tony) : [];

  expect(steps[0]).toMatchObject({ kind: 'prompt', who: 'Pearl' });
  expect(steps.at(-1)).toMatchObject({ kind: 'tool', status: 'running' });
  expect(owen && sessions.steps(owen).length).toBeGreaterThan(0);
});

test('the owner steers an agent, which answers in the demo', () => {
  const later: (() => void)[] = [];
  const sessions = localAgentSessions(
    localStore(null),
    () => 1,
    (run) => later.push(run),
  );

  let heard = 0;

  sessions.subscribe(() => heard++);

  if (tony) sessions.send(tony, 'check cancel too');

  for (const run of later) run();

  const steps = tony ? sessions.steps(tony) : [];

  expect(steps.at(-2)).toMatchObject({ kind: 'prompt', who: 'owner', text: 'check cancel too' });
  expect(steps.at(-1)).toMatchObject({ kind: 'text', text: 'Beleza' });
  expect(heard).toBe(2);
});
