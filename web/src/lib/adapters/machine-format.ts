import type { Guard, MachineState, StateMachine, Transition, Trigger } from './state-machines.ts';

/**
 * The state machine doc format. One machine per doc, in the `machines`
 * folder:
 *
 *   # WhatsappMessage.status
 *
 *   One outgoing message, from the queue to the reader.
 *
 *   - type: StatusState
 *   - source: app/src/main/java/club/chat/WhatsappMessage.kt:3
 *   - initial: pending
 *
 *   ## States
 *
 *   - pending: queued on the device
 *   - read [final]: the contact opened it
 *   - failed [final, failure]: gave up
 *   - linked [runs Outbox.state]: a state can run another machine
 *
 *   ## Transitions
 *
 *   - pending -> inflight: on send, when Outbox.state is draining
 *   - inflight -> failed: on error
 *   - linking -> expired: after 60s
 *   - * -> idle: on AdbBridge.state -> offline
 *
 * A move's clauses, comma-separated: `on <event>`, `on <Machine> -> <state>`
 * (follows another machine), `when <Machine> is <state>` (a guard) and
 * `after <n>ms|s|m|h|d`. `*` moves from every state that is not final.
 * Other `##` sections are notes and are kept as they are.
 */

type Meta = { id: string; projectId: string; docId: string };

const MACHINE = String.raw`[A-Z]\w*\.\w+`;
const STATE_LINE = /^- `?(\w+)`?(?:\s*\[([^\]]*)\])?(?::\s*(.*))?$/;
const MOVE_LINE = /^- `?(\*|\w+)`?\s*(?:->|→)\s*`?(\w+)`?(?::\s*(.*))?$/;
const FIELD_LINE = /^- (\w+):\s*(.+)$/;
const FOLLOWS = new RegExp(String.raw`^on (${MACHINE})\s*(?:->|→)\s*(\w+)$`);
const EVENT = /^on (.+)$/;
const GUARD = new RegExp(String.raw`^when (${MACHINE}) is (\w+)$`);
const AFTER = /^after (\d+(?:ms|s|m|h|d))$/;

/** The doc cut into its preamble and its `##` sections, by lowercase heading. */
function sections(markdown: string) {
  const out = new Map<string, string[]>([['', []]]);
  let current = '';
  let title = '';
  for (const raw of markdown.split('\n')) {
    const line = raw.trim();

    if (line.startsWith('# ')) title = line.slice(2).trim();
    else if (line.startsWith('## ')) {
      current = line.slice(3).trim().toLowerCase();
      out.set(current, []);
    } else if (line) out.get(current)?.push(line);
  }

  return { title, out };
}

function parseState(line: string, problems: string[]): MachineState | null {
  const match = STATE_LINE.exec(line);

  if (!match) {
    problems.push(`Not a state: "${line}"`);

    return null;
  }

  const flags = (match[2] ?? '')
    .split(',')
    .map((f) => f.trim())
    .filter(Boolean);

  const runs =
    flags
      .find((f) => f.startsWith('runs '))
      ?.slice(5)
      .trim() ?? null;

  for (const f of flags) {
    if (f !== 'final' && f !== 'failure' && !f.startsWith('runs '))
      problems.push(`Unknown flag "${f}" on ${match[1]}`);
  }

  return {
    name: match[1] ?? '',
    description: match[3]?.trim() ?? '',
    final: flags.includes('final') || flags.includes('failure'),
    failure: flags.includes('failure'),
    runs,
  };
}

function parseClause(clause: string, triggers: Trigger[], guards: Guard[]): boolean {
  const follows = FOLLOWS.exec(clause);
  const guard = GUARD.exec(clause);
  const after = AFTER.exec(clause);
  const event = EVENT.exec(clause);

  if (follows)
    triggers.push({ kind: 'follows', machine: follows[1] ?? '', state: follows[2] ?? '' });
  else if (guard) guards.push({ machine: guard[1] ?? '', state: guard[2] ?? '' });
  else if (after) triggers.push({ kind: 'after', duration: after[1] ?? '' });
  else if (event) triggers.push({ kind: 'event', name: event[1]?.trim() ?? '' });

  return Boolean(follows ?? guard ?? after ?? event);
}

function parseMove(line: string, problems: string[]): Transition | null {
  const match = MOVE_LINE.exec(line.replaceAll('`', ''));

  if (!match) {
    problems.push(`Not a move: "${line}"`);

    return null;
  }

  const triggers: Trigger[] = [];
  const guards: Guard[] = [];
  const clauses = (match[3] ?? '')
    .split(',')
    .map((c) => c.trim())
    .filter(Boolean);

  for (const clause of clauses) {
    if (!parseClause(clause, triggers, guards))
      problems.push(`Unknown clause "${clause}" in ${match[1]} -> ${match[2]}`);
  }

  return { from: match[1] ?? '', to: match[2] ?? '', triggers, guards };
}

/** Moves that name a state the doc never lists, or leave a final one. */
function checkMoves(states: MachineState[], moves: Transition[], problems: string[]) {
  const byName = new Map(states.map((s) => [s.name, s]));
  for (const t of moves) {
    for (const name of [t.from, t.to]) {
      if (name !== '*' && !byName.has(name))
        problems.push(`Unknown state "${name}" in ${t.from} -> ${t.to}`);
    }

    if (byName.get(t.from)?.final) problems.push(`${t.from} is final but moves to ${t.to}`);
  }
}

function fieldsOf(preamble: string[]) {
  const fields = new Map<string, string>();
  const prose: string[] = [];
  for (const line of preamble) {
    const match = FIELD_LINE.exec(line);

    if (match) fields.set(match[1]?.toLowerCase() ?? '', match[2]?.trim() ?? '');
    else prose.push(line);
  }

  return { fields, description: prose.join(' ') };
}

export function parseMachine(markdown: string, meta: Meta): StateMachine {
  const problems: string[] = [];
  const { title, out } = sections(markdown);
  const { fields, description } = fieldsOf(out.get('') ?? []);
  const states = (out.get('states') ?? []).flatMap((l) => parseState(l, problems) ?? []);
  const transitions = (out.get('transitions') ?? []).flatMap((l) => parseMove(l, problems) ?? []);
  checkMoves(states, transitions, problems);
  const [file = '', line = '0'] = (fields.get('source') ?? '').split(':');
  const initial = fields.get('initial') ?? states[0]?.name ?? '';

  if (!states.some((s) => s.name === initial))
    problems.push(`The initial state "${initial}" is not listed`);

  if (!/^\w+\.\w+$/.test(title)) problems.push('The title must be Owner.field');

  const [owner = title, field = ''] = title.split('.');

  return {
    ...meta,
    name: title,
    owner,
    field,
    typeName: fields.get('type') ?? '',
    description,
    file,
    line: Number(line) || 0,
    initial,
    states,
    transitions,
    markdown,
    problems,
  };
}

/** Parses every machine, then flags the ones they lean on that do not exist. */
export function parseMachines(docs: { markdown: string; meta: Meta }[]): StateMachine[] {
  const machines = docs.map((d) => parseMachine(d.markdown, d.meta));
  const byName = new Map(machines.map((m) => [m.name, m]));
  for (const m of machines) {
    for (const ref of refsOf(m)) {
      const target = byName.get(ref.machine);

      if (!target) m.problems.push(`Unknown machine ${ref.machine}`);
      else if (ref.state && !target.states.some((s) => s.name === ref.state)) {
        m.problems.push(`${ref.machine} has no state "${ref.state}"`);
      }
    }
  }

  return machines;
}

const refsOf = (m: StateMachine) => [
  ...m.transitions.flatMap((t) => [
    ...t.guards,
    ...t.triggers.flatMap((tr) =>
      tr.kind === 'follows' ? [{ machine: tr.machine, state: tr.state }] : [],
    ),
  ]),
  ...m.states.flatMap((s) => (s.runs ? [{ machine: s.runs, state: '' }] : [])),
];
