import { agentSessions } from '../adapters/index.ts';
import type { SessionStep } from '../adapters/agent-sessions.ts';
import type { TailStep } from '../components/AgentProfile.svelte';
import type { Agent } from '../proto/Agent.ts';

/** The page of an agent's live session. */
export const sessionHref = (projectId: string, name: string) =>
  `/p/${projectId}/a/${encodeURIComponent(name)}`;

const asTail = (step: SessionStep): TailStep => {
  if (step.kind === 'tool')
    return { kind: 'tool', name: step.name, summary: step.summary, status: step.status };

  if (step.kind === 'thinking') return { kind: 'note', icon: 'zap', text: step.text };

  return step.kind === 'prompt'
    ? {
        kind: 'note',
        icon: 'corner-down-right',
        text: `${step.who === 'owner' ? 'You' : step.who}: ${step.text}`,
      }
    : { kind: 'note', icon: 'message', text: step.text };
};

/** The last few entries of an agent's session, oldest first: what `tail -3` of its transcript shows. */
export const sessionTail = (agent: Agent, count = 3): TailStep[] =>
  agentSessions.steps(agent).slice(-count).map(asTail);
