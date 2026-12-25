import type { Agent } from '../proto/Agent.ts';
import type { InboxItem } from '../proto/InboxItem.ts';
import type { Machine } from '../proto/Machine.ts';
import type { Message } from '../proto/Message.ts';
import type { Team } from '../proto/Team.ts';
import type { Thread } from '../proto/Thread.ts';
import { at, member, mention, message, text } from './workspace-seed.ts';

/** The rest of the v9 scenario: the dune and infra projects, machines and the inbox. */

export const projectList = [
  { id: 'club-device', name: 'club-device' },
  { id: 'dune', name: 'dune' },
  { id: 'infra', name: 'infra' },
];

export const moreTeams: Team[] = [
  {
    id: 'dune-core',
    project_id: 'dune',
    name: 'Core',
    icon: 'code',
    lead: 'Pearl',
    members: ['Pearl', 'Ada', 'Leo'],
  },
  {
    id: 'infra-ops',
    project_id: 'infra',
    name: 'Ops',
    icon: 'server',
    lead: 'Pearl',
    members: ['Pearl', 'Ivo'],
  },
];

export const moreAgents: Agent[] = [
  member('dune-core', 'Pearl', 'orchestrator', 'claude', 'opus'),
  member(
    'dune-core',
    'Ada',
    'developer',
    'claude',
    'sonnet',
    'working',
    'fuzz adb bridge',
    'devbox',
  ),
  member('dune-core', 'Leo', 'developer', 'claude', 'sonnet'),
  member('infra-ops', 'Pearl', 'orchestrator', 'claude', 'opus', 'waiting_owner', 'waiting on you'),
  member('infra-ops', 'Ivo', 'operator', 'codex', 'gpt'),
];

export const moreThreads: Thread[] = [
  {
    id: 'dune-agents',
    project_id: 'dune',
    title: 'agents',
    kind: 'feature',
    parent: null,
    participants: ['Pearl', 'Ada', 'Leo'],
  },
  {
    id: 'dune-fuzz-adb',
    project_id: 'dune',
    title: 'fuzz adb bridge',
    kind: 'work_item',
    parent: 'dune-agents',
    participants: ['Pearl', 'Ada'],
  },
  {
    id: 'infra-agents',
    project_id: 'infra',
    title: 'agents',
    kind: 'feature',
    parent: null,
    participants: ['Pearl', 'Ivo'],
  },
  {
    id: 'infra-nginx',
    project_id: 'infra',
    title: 'nginx rate limit',
    kind: 'work_item',
    parent: 'infra-agents',
    participants: ['Pearl', 'Ivo'],
  },
];

export const moreMessages: Message[] = [
  message('dune-m1', 'dune-agents', 'Pearl', at(10, 5), [
    text('Fuzzing the adb bridge in its own thread.'),
  ]),
  message('dune-m2', 'dune-fuzz-adb', 'Ada', at(15, 50), [
    text('Tests green, pentest 0 findings. Improver left 1 note.'),
    {
      kind: 'tool_call',
      name: 'run_task',
      summary: 'test · on devbox · 214 passed',
      status: 'done',
    },
  ]),
  message('dune-m3', 'dune-fuzz-adb', 'Pearl', at(15, 55), [
    text('Merge ready for you.'),
    {
      kind: 'approval',
      title: 'merge: fuzz adb bridge',
      summary: 'tests green · pentest 0 findings · improver: 1 note',
      doc: null,
    },
  ]),
  message('infra-m1', 'infra-agents', 'Pearl', at(11, 0), [
    text('New rate-limit config is in review.'),
  ]),
  message('infra-m2', 'infra-nginx', 'Ivo', at(16, 2), [
    text('Config tested on staging. '),
    mention('Pearl'),
    text(' ready for prod.'),
  ]),
  message('infra-m3', 'infra-nginx', 'Pearl', at(16, 10), [
    text('Deploy needs you.'),
    {
      kind: 'approval',
      title: 'deploy: nginx rate limit',
      summary: 'reload nginx on prod with the new config',
      doc: null,
    },
  ]),
];

export const seedInbox: InboxItem[] = [
  {
    id: 'inbox-plan',
    project_id: 'club-device',
    kind: 'plan',
    title: 'Plan v2 ready',
    summary: 'Pearl wants to start the WA login flow: 4 devs, Keystore for tokens, ~2 days.',
    thread_id: 'club-wa-login',
    message_id: 'club-m6',
    created_at: at(16, 40),
  },
  {
    id: 'inbox-deploy',
    project_id: 'infra',
    kind: 'deploy',
    title: 'Deploy to prod',
    summary: 'Pearl wants to reload nginx on prod with the new rate-limit config.',
    thread_id: 'infra-nginx',
    message_id: 'infra-m3',
    created_at: at(16, 10),
  },
  {
    id: 'inbox-merge',
    project_id: 'dune',
    kind: 'merge',
    title: 'Merge ready',
    summary: 'fuzz adb bridge: tests green, pentest 0 findings, improver 1 note.',
    thread_id: 'dune-fuzz-adb',
    message_id: 'dune-m3',
    created_at: at(15, 55),
  },
];

function machine(
  name: string,
  kind: Machine['kind'],
  usage: Machine['usage'],
  usedBy: string[] = [],
): Machine {
  return { id: name, name, kind, online: usage !== null, version: '0.1.0', usage, used_by: usedBy };
}

export const seedMachines: Machine[] = [
  machine('build-box', 'node', { cpu_pct: 72, mem_pct: 32, disk_pct: 28 }, ['Mark', 'Leo']),
  machine('devbox', 'node', { cpu_pct: 18, mem_pct: 47, disk_pct: 61 }, ['Tony', 'Ada']),
  machine('mac', 'node', null),
  machine('prod', 'ssh', null),
];
