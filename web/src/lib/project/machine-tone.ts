import type { StateMachine } from '../adapters/state-machines.ts';

export type StateRole = 'initial' | 'state' | 'done' | 'failed';

const FAILURE = /fail|error|cancel|reject|expired|dead|abort/i;

/** The start, a state on the way, or an end: a good one or a failure. */
export function stateRole(m: StateMachine, name: string): StateRole {
  if (name === m.initial) return 'initial';

  const state = m.states.find((s) => s.name === name);

  if (state && state.next.length > 0) return 'state';

  return FAILURE.test(name) ? 'failed' : 'done';
}

export const ROLE_LABEL: Record<StateRole, string> = {
  initial: 'start',
  state: 'state',
  done: 'terminal',
  failed: 'terminal · failure',
};
