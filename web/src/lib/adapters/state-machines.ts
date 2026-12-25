/**
 * A state machine declared in the code: a `state` type inside a struct, and
 * the field that holds it. Each state lists the states it may move to; a
 * state with none is terminal.
 *
 *   struct WhatsappMessage {
 *     state StatusState { pending: failed | inflight, …, read: terminal }
 *     status: StatusState
 *   }
 */
export type MachineState = {
  name: string;
  next: string[];
  /** What moves it, by target state, when the code names it. */
  on?: Record<string, string>;
};

export type StateMachine = {
  id: string;
  projectId: string;
  /** The struct that holds it: `WhatsappMessage`. */
  owner: string;
  /** The field of that type: `status`. */
  field: string;
  /** The state type: `StatusState`. */
  typeName: string;
  file: string;
  line: number;
  /** The first state; the others follow from it. */
  initial: string;
  states: MachineState[];
  /** The declaration as written in the code. */
  definition: string;
};

/** Every move, as `from → to`. */
export const transitionsOf = (m: StateMachine) =>
  m.states.flatMap((s) => s.next.map((to) => ({ from: s.name, to, on: s.on?.[to] })));
