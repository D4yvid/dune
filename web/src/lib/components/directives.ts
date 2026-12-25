/**
 * dune directives (DESIGN §11.9): `{!@<directive>(<key>: <value>, ...)!}` cites something in a
 * message, doc or comment. Keys are snake_case; values are double-quoted strings (with `\"` and
 * `\\` escapes), numbers or booleans. `\{!` is a literal `{!`. A malformed one stays text.
 */
export type DirectiveValue = string | number | boolean;
export type Directive = { name: string; args: Record<string, DirectiveValue> };
export type DirectiveSegment = { text: string } | { directive: Directive; raw: string };

const NAME = /^[a-z][a-z\d-]*/;
const KEY = /^[a-z_][a-z\d_]*/;
const NUMBER = /^-?\d+(\.\d+)?/;
const SPACE = /^\s*/;

/** Reads one value at the start of `rest`: its value and how many characters it took. */
function readValue(rest: string): [DirectiveValue, number] | null {
  if (rest.startsWith('"')) return readString(rest);

  if (rest.startsWith('true')) return [true, 4];

  if (rest.startsWith('false')) return [false, 5];

  const number = NUMBER.exec(rest);

  return number ? [Number(number[0]), number[0].length] : null;
}

function readString(rest: string): [string, number] | null {
  let out = '';

  for (let i = 1; i < rest.length; i++) {
    const c = rest[i];

    if (c === '"') return [out, i + 1];

    if (c === '\\') {
      i++;
      out += rest[i] ?? '';
    } else out += c;
  }

  return null;
}

/** Reads `key: value, key: value)` up to and including the closing parenthesis. */
function readArgs(rest: string): [Record<string, DirectiveValue>, number] | null {
  const args: Record<string, DirectiveValue> = {};
  let at = SPACE.exec(rest)?.[0].length ?? 0;

  while (rest[at] !== ')') {
    const key = KEY.exec(rest.slice(at))?.[0];

    if (!key || rest[at + key.length] !== ':') return null;

    at += key.length + 1;
    at += SPACE.exec(rest.slice(at))?.[0].length ?? 0;
    const value = readValue(rest.slice(at));

    if (!value) return null;

    args[key] = value[0];
    at += value[1];
    at += SPACE.exec(rest.slice(at))?.[0].length ?? 0;

    if (rest[at] === ',') at += 1 + (SPACE.exec(rest.slice(at + 1))?.[0].length ?? 0);
    else if (rest[at] !== ')') return null;
  }

  return [args, at + 1];
}

/** The directive starting at `text[from]` (on its `{!@`), with its length; null when malformed. */
function readDirective(text: string, from: number): [Directive, number] | null {
  const rest = text.slice(from + 3);
  const name = NAME.exec(rest)?.[0];

  if (!name || rest[name.length] !== '(') return null;

  const args = readArgs(rest.slice(name.length + 1));

  if (!args || !rest.startsWith('!}', name.length + 1 + args[1])) return null;

  return [{ name, args: args[0] }, 3 + name.length + 1 + args[1] + 2];
}

/** Splits text at each well-formed directive; the rest, escapes resolved, stays text. */
export function parseDirectives(text: string): DirectiveSegment[] {
  const segments: DirectiveSegment[] = [];
  let buffer = '';

  for (let i = 0; i < text.length; i++) {
    if (text.startsWith('\\{!', i)) {
      buffer += '{!';
      i += 2;
      continue;
    }

    const found = text.startsWith('{!@', i) ? readDirective(text, i) : null;

    if (!found) {
      buffer += text[i];
      continue;
    }

    if (buffer) segments.push({ text: buffer });

    buffer = '';
    segments.push({ directive: found[0], raw: text.slice(i, i + found[1]) });
    i += found[1] - 1;
  }

  if (buffer) segments.push({ text: buffer });

  return segments;
}

const quote = (value: DirectiveValue) =>
  typeof value === 'string'
    ? `"${value.replaceAll('\\', '\\\\').replaceAll('"', '\\"')}"`
    : String(value);

/** Writes a directive: `{!@work-item(id: "CLUB-28")!}`. */
export function formatDirective(name: string, args: Record<string, DirectiveValue>): string {
  const list = Object.entries(args).map(([key, value]) => `${key}: ${quote(value)}`);

  return `{!@${name}(${list.join(', ')})!}`;
}

/** Text for a one-line plain view: each directive as its first argument (`TokenStore.save`). */
export function plainDirectives(text: string): string {
  return parseDirectives(text)
    .map((s) => ('text' in s ? s.text : String(Object.values(s.directive.args)[0] ?? s.raw)))
    .join('');
}
