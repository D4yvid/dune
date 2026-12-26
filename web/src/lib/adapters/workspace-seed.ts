import { agentId } from './agent-ids.ts';
import type { Agent } from '../proto/Agent.ts';
import type { Message } from '../proto/Message.ts';
import type { MessagePart } from '../proto/MessagePart.ts';
import type { Team } from '../proto/Team.ts';
import type { Thread } from '../proto/Thread.ts';

/** v9's club-device scenario (invented data), verbatim from the mockup. */

export const at = (hour: number, minute: number) => new Date(2026, 11, 24, hour, minute).getTime();

export function member(
  team: string,
  name: string,
  role: string,
  engine: string,
  model: string,
  status: Agent['status'] = 'idle',
  activity: string | null = null,
  machine: string | null = null,
): Agent {
  return {
    name,
    team_id: team,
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

export const text = (value: string): MessagePart => ({ kind: 'text', text: value });
/** A mention part carries the agent's id, so it survives a rename. */
export const mention = (agent: string): MessagePart => ({ kind: 'mention', agent: agentId(agent) });

export function message(
  id: string,
  thread: string,
  author: string,
  time: number,
  parts: MessagePart[],
  seen: string[] = [],
): Message {
  return { id, thread_id: thread, author, at: time, parts, seen_by: seen };
}

export const clubTeams: Team[] = [
  {
    id: 'club-leads',
    project_id: 'club-device',
    name: 'Leads',
    icon: 'users',
    lead: 'Pearl',
    members: ['Pearl', 'CEO', 'CTO'],
  },
  {
    id: 'club-devs',
    project_id: 'club-device',
    name: 'Devs',
    icon: 'code',
    lead: 'Tony',
    members: ['Tony', 'Mark', 'Leo', 'Owen', 'Hugo'],
  },
  {
    id: 'club-quality',
    project_id: 'club-device',
    name: 'Quality',
    icon: 'shield',
    lead: 'Saul',
    members: ['Saul', 'John', 'Pentest'],
  },
];

export const clubAgents: Agent[] = [
  member(
    'club-leads',
    'Pearl',
    'orchestrator',
    'claude',
    'opus',
    'waiting_owner',
    'waiting on you',
  ),
  member('club-leads', 'CEO', 'owner (non-technical)', 'gpt', 'gpt'),
  member('club-leads', 'CTO', 'tech lead', 'claude', 'opus'),
  member(
    'club-devs',
    'Tony',
    'reverse engineer',
    'claude',
    'opus',
    'working',
    'explore LoginManager',
    'devbox',
  ),
  member('club-devs', 'Mark', 'developer', 'codex', 'gpt', 'working', 'build', 'build-box'),
  member('club-devs', 'Leo', 'developer', 'claude', 'sonnet', 'working', 'fuzz 3/12', 'build-box'),
  member('club-devs', 'Owen', 'developer', 'claude', 'sonnet'),
  member('club-devs', 'Hugo', 'developer', 'claude', 'sonnet'),
  member('club-quality', 'Saul', 'plan reviewer', 'kimi', 'kimi'),
  member('club-quality', 'John', 'tester', 'claude', 'sonnet'),
  member(
    'club-quality',
    'Pentest',
    'pentesters ×4',
    'claude',
    'sonnet',
    'idle',
    'after merge-ready',
  ),
];

const participants = clubAgents.map((a) => a.name);

export const clubThreads: Thread[] = [
  {
    id: 'club-agents',
    project_id: 'club-device',
    title: 'agents',
    kind: 'feature',
    parent: null,
    participants,
  },
  {
    id: 'club-wa-login',
    project_id: 'club-device',
    title: 'WA login flow',
    kind: 'feature',
    parent: 'club-agents',
    participants: ['Pearl', 'CEO', 'CTO', 'Tony', 'Saul', 'Mark', 'Leo', 'John', 'Pentest'],
  },
  {
    id: 'club-fuzz',
    project_id: 'club-device',
    title: 'fuzz adb bridge',
    kind: 'work_item',
    parent: 'club-agents',
    participants: ['Leo', 'Mark'],
  },
];

const wa = 'club-wa-login';

export const clubMessages: Message[] = [
  message(
    'club-m1',
    wa,
    'Pearl',
    at(16, 21),
    [
      text('New task from you: WA login flow. '),
      mention('CEO'),
      text(' explain value, '),
      mention('CTO'),
      text(' risks, '),
      mention('Tony'),
      text(' map the login classes.'),
    ],
    ['CEO', 'CTO', 'Tony', 'Saul', 'Mark'],
  ),
  message('club-m2', wa, 'CEO', at(16, 23), [
    text('In plain words: users log in once and the device stays linked. Good for retention. Go.'),
  ]),
  message('club-m3', wa, 'CTO', at(16, 24), [
    text('Risk: session tokens stored on disk in clear. Needs Android Keystore. Cost: +1 day.'),
  ]),
  message('club-m4', wa, 'Tony', at(16, 30), [
    text('Found it. Renamed in the graph:'),
    {
      kind: 'tool_call',
      name: 'codegraph.rename',
      summary: 'a.b.c → LoginManager · a.b.d → TokenStore (exact, 31 refs)',
      status: 'done',
    },
  ]),
  message('club-m5', wa, 'Saul', at(16, 38), [
    mention('Pearl'),
    text(' plan v2 ok after the Keystore change. Improver left 2 notes.'),
  ]),
  message('club-m6', wa, 'Pearl', at(16, 40), [
    text('Plan ready for you.'),
    {
      kind: 'approval',
      title: 'plan v2: WA login flow',
      summary:
        '4 devs · 4 pentesters · est. 2 days\nCEO ok · CTO ok (Keystore) · Saul ok · improver: 2 notes',
      doc: 'plan-v2',
    },
  ]),
  message('club-m7', wa, 'Mark', at(16, 41), [
    text('Prepping the worktree while we wait. '),
    mention('Leo'),
    text(' take the fuzz harness?'),
    {
      kind: 'tool_call',
      name: 'run_task',
      summary: 'build · on build-box · queued 1/2',
      status: 'running',
    },
  ]),
  message('club-m8', 'club-fuzz', 'Leo', at(16, 45), [
    text('Harness compiles. Starting 12 corpora on build-box.'),
    {
      kind: 'tool_call',
      name: 'run_task',
      summary: 'fuzz · on build-box · 3/12',
      status: 'running',
    },
  ]),
  message('club-m9', 'club-agents', 'Pearl', at(9, 2), [
    text('Morning. Two threads open: WA login flow and fuzz adb bridge.'),
  ]),
];
