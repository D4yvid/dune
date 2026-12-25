/**
 * A state machine, written as a markdown doc in a fixed format (see
 * machine-format.ts). Machines may lean on each other: a move can wait
 * for another machine's state, follow another machine's move, and a state
 * can run a whole machine of its own.
 */

/** `when Outbox.state is draining`: the move only happens while that holds. */
export type Guard = { machine: string; state: string };

export type Trigger =
  /** `on send`: something the code does. */
  | { kind: 'event'; name: string }
  /** `on DeviceLogin.link -> expired`: another machine moving. */
  | { kind: 'follows'; machine: string; state: string }
  /** `after 60s`: time passing in the state. */
  | { kind: 'after'; duration: string };

export type Transition = {
  /** A state name, or `*` for every state that is not final. */
  from: string;
  to: string;
  triggers: Trigger[];
  guards: Guard[];
};

export type MachineState = {
  name: string;
  description: string;
  final: boolean;
  /** A final state that means it went wrong. */
  failure: boolean;
  /** The machine this state runs while it is in it: `Outbox.state`. */
  runs: string | null;
};

export type StateMachine = {
  id: string;
  projectId: string;
  /** The doc it is written in. */
  docId: string;
  /** `WhatsappMessage.status`: the owner and the field that holds the state. */
  name: string;
  owner: string;
  field: string;
  /** The state type in the code: `StatusState`. */
  typeName: string;
  description: string;
  file: string;
  line: number;
  initial: string;
  states: MachineState[];
  transitions: Transition[];
  markdown: string;
  /** What is wrong with the doc, in words; empty when it reads cleanly. */
  problems: string[];
};

export type Move = { from: string; to: string; transition: Transition };

/** Every move, with `*` spread over the states it stands for. */
export const movesOf = (m: StateMachine): Move[] =>
  m.transitions.flatMap((t) =>
    t.from === '*'
      ? m.states
          .filter((s) => !s.final && s.name !== t.to)
          .map((s) => ({ from: s.name, to: t.to, transition: t }))
      : [{ from: t.from, to: t.to, transition: t }],
  );

/** The machines this one leans on: in its guards, the moves it follows and the machines its states run. */
export const dependsOn = (m: StateMachine): string[] => [
  ...new Set([
    ...m.transitions.flatMap((t) => [
      ...t.guards.map((g) => g.machine),
      ...t.triggers.flatMap((tr) => (tr.kind === 'follows' ? [tr.machine] : [])),
    ]),
    ...m.states.flatMap((s) => (s.runs ? [s.runs] : [])),
  ]),
];

/** The machines that lean on this one. */
export const usedBy = (m: StateMachine, all: StateMachine[]) =>
  all.filter((other) => other.id !== m.id && dependsOn(other).includes(m.name));

/** One short line for a move's label: `send · Outbox.state = draining`. */
export const describeTransition = (t: Transition): string =>
  [
    ...t.triggers.map((tr) =>
      tr.kind === 'event'
        ? tr.name
        : tr.kind === 'after'
          ? `after ${tr.duration}`
          : `${tr.machine} becomes ${tr.state}`,
    ),
    ...t.guards.map((g) => `if ${g.machine} = ${g.state}`),
  ].join(' · ');
