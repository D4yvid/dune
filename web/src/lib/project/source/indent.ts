export type Indent = { unit: string; size: number };

const FALLBACK: Indent = { unit: '    ', size: 4 };

/**
 * The indent a file uses: tabs when most indented lines start with one,
 * otherwise the most common step between the indents of neighbouring lines.
 */
export function detectIndent(text: string): Indent {
  const lines = text.split('\n').filter((l) => l.trim() !== '');
  const tabbed = lines.filter((l) => l.startsWith('\t')).length;
  const spaced = lines.filter((l) => l.startsWith(' ')).length;

  if (tabbed > spaced) return { unit: '\t', size: 4 };

  const steps = new Map<number, number>();
  let previous = 0;
  for (const line of lines) {
    const width = line.length - line.trimStart().length;
    const step = Math.abs(width - previous);

    if (step > 1 && step <= 8) steps.set(step, (steps.get(step) ?? 0) + 1);

    previous = width;
  }

  const [best] = [...steps].sort((a, b) => b[1] - a[1] || a[0] - b[0]);

  return best ? { unit: ' '.repeat(best[0]), size: best[0] } : FALLBACK;
}
