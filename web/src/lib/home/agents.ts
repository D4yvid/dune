import type { OnboardingState } from '../adapters/setup.ts';
import { agents, type CatalogItem } from '../onboarding/catalog.ts';

/** Agents to pick from for a new conversation: the installed ones, or all when none is installed yet. */
export function pickerAgents(installed: string[]): CatalogItem[] {
  const chosen = agents.filter((agent) => installed.includes(agent.id));

  return chosen.length > 0 ? chosen : agents;
}

/** The catalog entry of an engine id, for names and logos. */
export const agentById = (id: string): CatalogItem | undefined =>
  agents.find((agent) => agent.id === id);

/** The engine the orchestrator runs on: the one chosen in Settings, else the first installed. */
export function defaultAgent(state: Pick<OnboardingState, 'installed' | 'defaultAgent'>): string {
  const choices = pickerAgents(state.installed);

  return choices.find((a) => a.id === state.defaultAgent)?.id ?? choices[0]?.id ?? 'claude-code';
}
