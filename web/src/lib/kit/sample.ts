import type { Agent } from '../proto/Agent.ts';

/** The v9 scenario (invented data), for the kit page. */
function agent(
  name: string,
  role: string,
  engine: string,
  model: string,
  status: Agent['status'],
  activity: string | null = null,
  machine: string | null = null,
): Agent {
  return {
    name,
    team_id: 'club-device',
    role,
    engine,
    model,
    status,
    activity,
    machine,
    picture: null,
    memory_lessons: 12,
  };
}

export const agents: Agent[] = [
  agent('Pearl', 'orchestrator', 'claude', 'opus', 'waiting_owner', 'waiting on you'),
  agent('Tony', 'reverse engineer', 'claude', 'opus', 'working', 'explore LoginManager', 'devbox'),
  agent('Mark', 'developer', 'codex', 'gpt', 'working', 'build', 'build-box'),
  agent('Leo', 'developer', 'claude', 'sonnet', 'working', 'fuzz adb bridge 3/12', 'build-box'),
  agent('CEO', 'owner (non-technical)', 'gpt', 'gpt', 'idle'),
  agent('CTO', 'tech lead', 'claude', 'opus', 'idle'),
  agent('Saul', 'plan reviewer', 'kimi', 'kimi', 'idle'),
  agent('John', 'tester', 'claude', 'sonnet', 'error', 'test runner crashed'),
];

/** Machines come from the workspace seed, so the kit and the app share them. */
export { seedMachines as machines } from '../adapters/workspace-seed-more.ts';
