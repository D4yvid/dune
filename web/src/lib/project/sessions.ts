import { agentSessions } from '../adapters/index.ts';
import { toolDisplay } from '../components/tool-display.ts';
import type { Agent } from '../proto/Agent.ts';

/** The page of an agent's live session. */
export const sessionHref = (projectId: string, name: string) =>
  `/p/${projectId}/a/${encodeURIComponent(name)}`;

/** The latest step of an agent's session, in a line: a tool call as `Label(summary)`, else its text. */
export function sessionNow(agent: Agent): string | undefined {
  const last = agentSessions.steps(agent).at(-1);

  if (!last) return undefined;

  return last.kind === 'tool' ? `${toolDisplay(last.name).label}(${last.summary})` : last.text;
}
