import { movesOf, type StateMachine } from '../adapters/state-machines.ts';

export type Placed = { name: string; x: number; y: number; layer: number };

export const COLUMN = 240;
export const ROW = 110;

/** Layer of each state: its longest path from the start, back edges ignored; final states share the last layer. */
function layers(m: StateMachine): Map<string, number> {
  const next = new Map<string, string[]>(m.states.map((s) => [s.name, []]));
  for (const move of movesOf(m)) next.get(move.from)?.push(move.to);
  const depth = new Map<string, number>([[m.initial, 0]]);
  const walk = (name: string, path: Set<string>) => {
    for (const to of next.get(name) ?? []) {
      if (path.has(to)) continue;

      const d = (depth.get(name) ?? 0) + 1;

      if ((depth.get(to) ?? -1) < d) {
        depth.set(to, d);
        walk(to, new Set([...path, to]));
      }
    }
  };

  walk(m.initial, new Set([m.initial]));

  for (const s of m.states) if (!depth.has(s.name)) depth.set(s.name, 0);

  const last = Math.max(...depth.values());

  for (const s of m.states) if (s.final) depth.set(s.name, last);

  return depth;
}

/** Columns left to right by layer, each column centred on the start's row; whole pixels only. */
export function layoutMachine(m: StateMachine): Placed[] {
  const depth = layers(m);
  const columns = new Map<number, string[]>();

  for (const s of m.states) {
    const layer = depth.get(s.name) ?? 0;
    columns.set(layer, [...(columns.get(layer) ?? []), s.name]);
  }

  return [...columns.entries()].flatMap(([layer, names]) =>
    names.map((name, i) => ({
      name,
      layer,
      x: layer * COLUMN,
      y: Math.round((i - (names.length - 1) / 2) * ROW),
    })),
  );
}
