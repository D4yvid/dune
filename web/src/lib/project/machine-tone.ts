import type { StateMachine } from '../adapters/state-machines.ts';

export type StateRole = 'initial' | 'state' | 'done' | 'failed';

/** The start, a state on the way, or an end: a good one or a failure, as the doc flags it. */
export function stateRole(m: StateMachine, name: string): StateRole {
  if (name === m.initial) return 'initial';

  const state = m.states.find((s) => s.name === name);

  if (!state?.final) return 'state';

  return state.failure ? 'failed' : 'done';
}

export const ROLE_LABEL: Record<StateRole, string> = {
  initial: 'start',
  state: 'state',
  done: 'final',
  failed: 'final · failure',
};
