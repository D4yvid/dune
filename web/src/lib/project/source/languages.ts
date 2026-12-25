import { markdown } from '@codemirror/lang-markdown';
import { xml } from '@codemirror/lang-xml';
import { StreamLanguage } from '@codemirror/language';
import { c, java, kotlin } from '@codemirror/legacy-modes/mode/clike';
import { shell } from '@codemirror/legacy-modes/mode/shell';
import { toml } from '@codemirror/legacy-modes/mode/toml';
import { yaml } from '@codemirror/legacy-modes/mode/yaml';
import type { Extension } from '@codemirror/state';

export type CodeLanguage = { label: string; extension: () => Extension };

const stream = (label: string, mode: Parameters<typeof StreamLanguage.define>[0]) => ({
  label,
  extension: () => StreamLanguage.define(mode),
});

const byExtension: Record<string, CodeLanguage> = {
  kt: stream('Kotlin', kotlin),
  kts: stream('Kotlin script', kotlin),
  java: stream('Java', java),
  c: stream('C', c),
  h: stream('C', c),
  sh: stream('Shell', shell),
  toml: stream('TOML', toml),
  yaml: stream('YAML', yaml),
  yml: stream('YAML', yaml),
  md: { label: 'Markdown', extension: () => markdown() },
  xml: { label: 'XML', extension: () => xml() },
};

const plain: CodeLanguage = { label: 'Plain text', extension: () => [] };

/** How to color a file, from its extension; plain text when it is unknown. */
export const languageFor = (path: string): CodeLanguage => {
  const ext = path.includes('.') ? (path.split('.').at(-1) ?? '') : '';

  return byExtension[ext.toLowerCase()] ?? plain;
};
