import { movesOf, type StateMachine, type Transition } from '../adapters/state-machines.ts';
import type { IconName } from '../icons/paths.ts';

/**
 * The machine unrolled into a tree that reads left to right. Each state is
 * drawn once where it is first reached (breadth first from the start);
 * a move back to a state already drawn ends in a copy of it, so no arrow
 * ever runs backwards: paused → draining → idle → (paused).
 *
 * Space is sized to what it holds: each column as wide as its widest
 * state, each gap as wide as its longest label, one row per leaf.
 */
export type Placed = { key: string; state: string; copy: boolean; x: number; y: number };
/** One part of a label: what moves it, or what must hold. */
export type Clause = { icon: IconName; text: string };
export type Link = { key: string; source: string; target: string; clauses: Clause[] };

export const ROW = 84;
/** A state that runs another machine carries one more line. */
const TALL_ROW = 104;
/** Estimates in px of the flow's type: a state name, a label character, an icon with its gap. */
const NAME_CHAR = 9;
const LABEL_CHAR = 7;
const ICON = 16;
const STATE_MIN = 132;
const GAP_MIN = 72;
/** Room before the first turn and between sibling turns (see StateMachineFlow). */
export const TURN_AT = 16;
export const TURN_STEP = 8;

type Branch = { key: string; state: string; copy: boolean; depth: number; children: Branch[] };

export const clausesOf = (t: Transition): Clause[] => [
  ...t.triggers.map((tr): Clause => {
    if (tr.kind === 'event') return { icon: 'zap', text: tr.name };

    if (tr.kind === 'after') return { icon: 'clock', text: tr.duration };

    return { icon: 'algorithm', text: `${tr.machine} = ${tr.state}` };
  }),
  ...t.guards.map((g): Clause => ({ icon: 'shield', text: `${g.machine} = ${g.state}` })),
];

/** Where each state may go, each target once, with every move's clauses. */
function targets(m: StateMachine) {
  const out = new Map<string, Map<string, Clause[]>>();
  for (const mv of movesOf(m)) {
    const row = out.get(mv.from) ?? new Map<string, Clause[]>();
    row.set(mv.to, [...(row.get(mv.to) ?? []), ...clausesOf(mv.transition)]);
    out.set(mv.from, row);
  }

  return out;
}

function grow(m: StateMachine, next: ReturnType<typeof targets>): Branch[] {
  const seen = new Set<string>();
  let copies = 0;
  const roots: Branch[] = [];
  const plant = (state: string) => {
    const root: Branch = { key: state, state, copy: false, depth: 0, children: [] };
    seen.add(state);
    roots.push(root);
    const queue = [root];
    for (let node = queue.shift(); node; node = queue.shift()) {
      for (const to of next.get(node.state)?.keys() ?? []) {
        const copy = seen.has(to);
        const key = copy ? `copy-${++copies}:${to}` : to;
        const child: Branch = { key, state: to, copy, depth: node.depth + 1, children: [] };
        node.children.push(child);

        if (!copy) {
          seen.add(to);
          queue.push(child);
        }
      }
    }
  };

  plant(m.initial);
  for (const s of m.states) if (!seen.has(s.name)) plant(s.name);

  return roots;
}

const labelWidth = (clauses: Clause[]) =>
  clauses.reduce((w, c) => w + ICON + c.text.length * LABEL_CHAR + 12, 0);

const stateWidth = (b: Branch) => Math.max(STATE_MIN, b.state.length * NAME_CHAR + 48);

/** The left edge of each depth: the widest state before it, then the longest label after it. */
function columns(all: Branch[], links: Link[]) {
  const depthOf = new Map(all.map((b) => [b.key, b.depth]));
  const deepest = Math.max(0, ...all.map((b) => b.depth));
  const xs = [0];
  for (let d = 0; d < deepest; d++) {
    const width = Math.max(0, ...all.filter((b) => b.depth === d).map(stateWidth));
    const out = links.filter((l) => depthOf.get(l.source) === d);
    const turns =
      TURN_AT +
      TURN_STEP * Math.max(0, ...out.map((l) => out.filter((o) => o.source === l.source).length));

    const label = Math.max(0, ...out.map((l) => labelWidth(l.clauses)));
    xs.push((xs[d] ?? 0) + width + Math.max(GAP_MIN, turns + label + 32));
  }

  return xs;
}

export function unrollMachine(m: StateMachine): { nodes: Placed[]; links: Link[] } {
  const next = targets(m);
  const roots = grow(m, next);
  const links: Link[] = [];
  const all: Branch[] = [];
  const walk = (b: Branch) => {
    all.push(b);
    for (const c of b.children) {
      links.push({
        key: `${b.key}->${c.key}`,
        source: b.key,
        target: c.key,
        clauses: next.get(b.state)?.get(c.state) ?? [],
      });

      walk(c);
    }
  };

  for (const r of roots) walk(r);

  const xs = columns(all, links);
  const nodes: Placed[] = [];
  const step = m.states.some((s) => s.runs) ? TALL_ROW : ROW;
  let row = 0;
  // Leaves take one row each, top to bottom; a parent sits in the middle of its children.
  const place = (b: Branch): number => {
    const rows = b.children.map(place);
    const y = rows.length ? ((rows[0] ?? 0) + (rows.at(-1) ?? 0)) / 2 : row++;
    nodes.push({
      key: b.key,
      state: b.state,
      copy: b.copy,
      x: xs[b.depth] ?? 0,
      y: Math.round(y * step),
    });

    return y;
  };

  for (const r of roots) place(r);

  return { nodes, links };
}
