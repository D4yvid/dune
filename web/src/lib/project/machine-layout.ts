import { describeTransition, movesOf, type StateMachine } from '../adapters/state-machines.ts';

/**
 * The machine unrolled into a tree that reads left to right. Each state is
 * drawn once where it is first reached (breadth first from the start);
 * a move back to a state already drawn ends in a copy of it, so no arrow
 * ever runs backwards: paused → draining → idle → (paused).
 */
export type Placed = { key: string; state: string; copy: boolean; x: number; y: number };
export type Link = { key: string; source: string; target: string; label: string };

export const COLUMN = 480;
export const ROW = 120;

type Branch = { key: string; state: string; copy: boolean; depth: number; children: Branch[] };

/** Where each state may go, each target once, with every move's words joined. */
function targets(m: StateMachine) {
  const out = new Map<string, Map<string, string[]>>();
  for (const mv of movesOf(m)) {
    const row = out.get(mv.from) ?? new Map<string, string[]>();
    const words = describeTransition(mv.transition);
    row.set(mv.to, [...(row.get(mv.to) ?? []), ...(words ? [words] : [])]);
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
        const child: Branch = {
          key: copy ? `copy-${++copies}:${to}` : to,
          state: to,
          copy,
          depth: node.depth + 1,
          children: [],
        };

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

/** Leaves take one row each, top to bottom; a parent sits in the middle of its children. */
function place(roots: Branch[]): Placed[] {
  const placed: Placed[] = [];
  let row = 0;
  const visit = (b: Branch): number => {
    const rows = b.children.map(visit);
    const y = rows.length ? ((rows[0] ?? 0) + (rows.at(-1) ?? 0)) / 2 : row++;
    placed.push({
      key: b.key,
      state: b.state,
      copy: b.copy,
      x: b.depth * COLUMN,
      y: Math.round(y * ROW),
    });

    return y;
  };

  for (const r of roots) visit(r);

  return placed;
}

export function unrollMachine(m: StateMachine): { nodes: Placed[]; links: Link[] } {
  const next = targets(m);
  const roots = grow(m, next);
  const links: Link[] = [];
  const walk = (b: Branch) => {
    for (const c of b.children) {
      const label = next.get(b.state)?.get(c.state)?.join(' / ') ?? '';
      links.push({ key: `${b.key}->${c.key}`, source: b.key, target: c.key, label });
      walk(c);
    }
  };

  for (const r of roots) walk(r);

  return { nodes: place(roots), links };
}
