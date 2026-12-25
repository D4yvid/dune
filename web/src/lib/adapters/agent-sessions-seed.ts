import type { Agent } from '../proto/Agent.ts';
import type { ToolStatus } from '../proto/ToolStatus.ts';

/** One entry of an agent's session, the way a coding agent's transcript reads. */
export type SessionStep =
  | { kind: 'prompt'; who: string; at: number; text: string }
  | { kind: 'thinking'; at: number; text: string }
  | { kind: 'text'; at: number; text: string }
  | {
      kind: 'tool';
      at: number;
      name: string;
      summary: string;
      status: ToolStatus;
      output?: string;
    };

type Draft = SessionStep extends infer S ? (S extends SessionStep ? Omit<S, 'at'> : never) : never;

const MIN = 60_000;
const D = 'app/src/main/java/club';

const SCRIPTS: Record<string, Draft[]> = {
  Tony: [
    {
      kind: 'prompt',
      who: 'Pearl',
      text: 'Map how @LoginManager links a device, for @work:CLUB-28. Note every state it can end in.',
    },
    {
      kind: 'thinking',
      text: 'Start from the class, then follow `link` into the token store and the state enum.',
    },
    { kind: 'tool', name: 'read', summary: `${D}/login/LoginManager.kt`, status: 'done' },
    {
      kind: 'tool',
      name: 'codegraph.callers',
      summary: 'LoginManager.link',
      status: 'done',
      output: 'DeviceLink.pair\nMainActivity.onLinkClicked',
    },
    {
      kind: 'text',
      text: '{!@code-reference(symbol: "LoginManager.link", file_name: "LoginManager.kt", kind: "method")!} posts the code, saves the token through {!@code-reference(symbol: "TokenStore.save", file_name: "TokenStore.kt", kind: "method")!}, and returns a {!@code-reference(symbol: "LinkState", file_name: "LinkState.kt", kind: "enum")!}.',
    },
    {
      kind: 'tool',
      name: 'grep',
      summary: '"LinkState\\." app/src',
      status: 'done',
      output: 'LoginManager.kt:41  LinkState.LINKED\nLoginManager.kt:47  LinkState.EXPIRED',
    },
    {
      kind: 'thinking',
      text: '{!@code-reference(symbol: "LinkState.IDLE", file_name: "LinkState.kt", kind: "enum_case")!} and {!@code-reference(symbol: "LinkState.LINKING", file_name: "LinkState.kt", kind: "enum_case")!} never come back from {!@code-reference(symbol: "LoginManager.link", file_name: "LoginManager.kt", kind: "method")!}; check whether {!@code-reference(symbol: "LoginManager.cancel", file_name: "LoginManager.kt", kind: "method")!} resets to {!@code-reference(symbol: "LinkState.IDLE", file_name: "LinkState.kt", kind: "enum_case")!}.',
    },
    { kind: 'tool', name: 'read', summary: `${D}/login/LinkState.kt`, status: 'running' },
  ],
  Mark: [
    {
      kind: 'prompt',
      who: 'Pearl',
      text: 'Build the release APK on build-box and report its size.',
    },
    {
      kind: 'tool',
      name: 'run_task',
      summary: './gradlew assembleRelease',
      status: 'running',
      output: '> Task :app:compileReleaseKotlin\n> Task :app:minifyReleaseWithR8',
    },
  ],
  Leo: [
    {
      kind: 'prompt',
      who: 'Pearl',
      text: 'Fuzz the adb bridge: 12 seeds, stop on the first crash.',
    },
    {
      kind: 'tool',
      name: 'run_task',
      summary: 'fuzz --seed 1..3 adb-bridge',
      status: 'done',
      output:
        'seed 1: 40k inputs, no crash\nseed 2: 40k inputs, no crash\nseed 3: 40k inputs, no crash',
    },
    { kind: 'text', text: 'Three seeds clean so far. Moving on to seed 4.' },
    { kind: 'tool', name: 'run_task', summary: 'fuzz --seed 4 adb-bridge', status: 'running' },
  ],
  Pearl: [
    { kind: 'prompt', who: 'owner', text: 'Get the WhatsApp login working on the device.' },
    { kind: 'thinking', text: 'Split it: Tony maps the flow, Saul reviews the plan, Mark builds.' },
    { kind: 'tool', name: 'task', summary: 'Tony · explore LoginManager', status: 'running' },
    {
      kind: 'text',
      text: 'The plan for #WA login flow is ready. It needs your approval before anyone writes code.',
    },
  ],
};

/** The session a seeded agent is in: its script, or one made from what it is doing. */
export function seedSession(agent: Agent, now: number): SessionStep[] {
  const drafts = SCRIPTS[agent.name] ?? fallback(agent);

  return drafts.map(
    (step, i) => ({ ...step, at: now - (drafts.length - i) * 3 * MIN }) as SessionStep,
  );
}

const fallback = (agent: Agent): Draft[] =>
  agent.activity && agent.status !== 'idle'
    ? [
        { kind: 'prompt', who: 'Pearl', text: `Please ${agent.activity}.` },
        { kind: 'tool', name: 'task', summary: agent.activity, status: 'running' },
      ]
    : [
        {
          kind: 'prompt',
          who: 'Pearl',
          text: `Stand by as ${agent.role}; I will hand you the next task.`,
        },
        { kind: 'text', text: 'Ready when you are.' },
      ];
