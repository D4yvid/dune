import type { Agent } from '../proto/Agent.ts';
import { type SessionStep, seedSession } from './agent-sessions-seed.ts';
import type { LocalStore } from './local-store.ts';

export type { SessionStep } from './agent-sessions-seed.ts';

/** What an agent is doing: its live session, as a transcript. */
export interface AgentSessionsAdapter {
  steps(agent: Agent): SessionStep[];
  /** The owner steers the agent: the message joins its session, and in the demo it answers. */
  send(agent: Agent, text: string): void;
  subscribe(listener: () => void): () => void;
}

const KEY = 'dune.agent-sessions';

export function localAgentSessions(
  store: LocalStore,
  now: () => number = Date.now,
  wait: (run: () => void, ms: number) => void = setTimeout,
): AgentSessionsAdapter {
  const listeners = new Set<() => void>();
  const started = now();
  const added = (): Record<string, SessionStep[]> =>
    store.get<Record<string, SessionStep[]>>(KEY) ?? {};

  const add = (name: string, step: SessionStep) => {
    const all = added();

    store.set(KEY, { ...all, [name]: [...(all[name] ?? []), step] });

    for (const listener of listeners) listener();
  };

  return {
    steps: (agent) => [...seedSession(agent, started), ...(added()[agent.name] ?? [])],
    send(agent, text) {
      add(agent.name, { kind: 'prompt', who: 'owner', at: now(), text });
      wait(() => add(agent.name, { kind: 'text', at: now(), text: 'Beleza' }), 900);
    },
    subscribe(listener) {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
  };
}
