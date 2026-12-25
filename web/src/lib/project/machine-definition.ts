/** A token of a machine's declaration, for colouring it like code. */
export type DefToken = {
  kind: 'keyword' | 'type' | 'state' | 'terminal' | 'punct' | 'text';
  text: string;
};

const KEYWORDS = new Set(['struct', 'state']);

/** Splits the declaration into tokens: keywords, type names, state names and `terminal`. */
export function tokenize(line: string, states: Set<string>): DefToken[] {
  return (line.match(/\s+|[A-Za-z_][\w]*|[^\sA-Za-z_]/g) ?? []).map((text) => {
    if (KEYWORDS.has(text)) return { kind: 'keyword', text };

    if (text === 'terminal') return { kind: 'terminal', text };

    if (states.has(text)) return { kind: 'state', text };

    if (/^[A-Z]/.test(text)) return { kind: 'type', text };

    if (/^[{}:|,?<>]$/.test(text)) return { kind: 'punct', text };

    return { kind: 'text', text };
  });
}
