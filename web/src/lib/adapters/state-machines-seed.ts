import type { MachineState, StateMachine } from './state-machines.ts';

/** `pending: failed | inflight` → a state; `terminal` means no way out. */
const states = (spec: Record<string, string>): MachineState[] =>
  Object.entries(spec).map(([name, next]) => ({
    name,
    next: next === 'terminal' ? [] : next.split('|').map((s) => s.trim()),
  }));

const definition = (
  owner: string,
  typeName: string,
  field: string,
  spec: Record<string, string>,
  rest: string[],
) =>
  [
    `struct ${owner} {`,
    `    state ${typeName} {`,
    ...Object.entries(spec).map(
      ([name, next], i, all) => `        ${name}: ${next}${i < all.length - 1 ? ',' : ''}`,
    ),
    '    }',
    '',
    `    ${field}: ${typeName}`,
    ...rest.map((line) => `    ${line}`),
    '}',
  ].join('\n');

const machine = (
  id: string,
  where: { file: string; line: number },
  owner: string,
  typeName: string,
  field: string,
  spec: Record<string, string>,
  rest: string[],
): StateMachine => ({
  id,
  projectId: 'club-device',
  owner,
  field,
  typeName,
  ...where,
  initial: Object.keys(spec)[0] ?? '',
  states: states(spec),
  definition: definition(owner, typeName, field, spec, rest),
});

export const clubStateMachines: StateMachine[] = [
  machine(
    'whatsapp-message-status',
    { file: 'app/src/main/java/club/chat/WhatsappMessage.kt', line: 3 },
    'WhatsappMessage',
    'StatusState',
    'status',
    {
      pending: 'failed | inflight',
      inflight: 'sent | delivered | read | failed',
      sent: 'delivered | read | failed',
      delivered: 'read',
      read: 'terminal',
      failed: 'terminal',
    },
    ['id: MessageId', 'body: String', 'sentAt: Instant?'],
  ),
  machine(
    'wa-link',
    { file: 'app/src/main/java/club/device/login/DeviceLogin.kt', line: 3 },
    'DeviceLogin',
    'LinkState',
    'link',
    {
      idle: 'linking',
      linking: 'linked | idle',
      linked: 'expired',
      expired: 'linking',
    },
    ['phone: String', 'expiresAt: Instant?'],
  ),
  machine(
    'adb-bridge',
    { file: 'app/src/main/java/club/device/adb/BridgeState.kt', line: 3 },
    'AdbBridge',
    'BridgeState',
    'state',
    {
      offline: 'connecting',
      connecting: 'online | offline',
      online: 'offline',
    },
    ['serial: String'],
  ),
];
