export type DiffLine = { kind: 'same' | 'added' | 'removed'; text: string };

type Table = number[][];

const at = (table: Table, i: number, j: number) => table[i]?.[j] ?? 0;

/** lcs[i][j]: the longest common run of a[i..] and b[j..]. */
function lcsTable(a: string[], b: string[]): Table {
  const table: Table = Array.from({ length: a.length + 1 }, () =>
    new Array<number>(b.length + 1).fill(0),
  );

  for (let i = a.length - 1; i >= 0; i--) {
    const row = table[i] ?? [];

    for (let j = b.length - 1; j >= 0; j--) {
      row[j] =
        a[i] === b[j]
          ? at(table, i + 1, j + 1) + 1
          : Math.max(at(table, i + 1, j), at(table, i, j + 1));
    }
  }

  return table;
}

/** The next step of the walk: keep a shared line, else take from `after` or drop from `before`. */
function step(a: string[], b: string[], table: Table, i: number, j: number): DiffLine['kind'] {
  if (i < a.length && j < b.length && a[i] === b[j]) return 'same';

  const canAdd = j < b.length;

  if (canAdd && (i >= a.length || at(table, i, j + 1) >= at(table, i + 1, j))) return 'added';

  return 'removed';
}

/** A line diff by longest common subsequence: what turned `before` into `after`. */
export function lineDiff(before: string, after: string): DiffLine[] {
  const a = before === '' ? [] : before.split('\n');
  const b = after === '' ? [] : after.split('\n');
  const table = lcsTable(a, b);
  const out: DiffLine[] = [];
  let i = 0;
  let j = 0;

  while (i < a.length || j < b.length) {
    const kind = step(a, b, table, i, j);

    out.push({ kind, text: (kind === 'removed' ? a[i] : b[j]) ?? '' });

    if (kind !== 'added') i++;

    if (kind !== 'removed') j++;
  }

  return out;
}
