import type { IconName } from '../../icons/paths.ts';

export type FileIcon = { icon: IconName; color: string };

const lang = (icon: IconName, color: string): FileIcon => ({ icon, color });

/** A file's icon and colour from its extension: a pixel badge per main language, a plain page otherwise. */
const BY_EXTENSION: Record<string, FileIcon> = {
  c: lang('lang-c', 'var(--blue)'),
  h: lang('lang-c', 'var(--blue)'),
  cpp: lang('lang-cpp', 'var(--blue)'),
  cc: lang('lang-cpp', 'var(--blue)'),
  hpp: lang('lang-cpp', 'var(--blue)'),
  java: lang('lang-java', 'var(--orange)'),
  kt: lang('lang-kotlin', 'var(--purple)'),
  kts: lang('lang-kotlin', 'var(--purple)'),
  rs: lang('lang-rust', 'var(--orange)'),
  go: lang('lang-go', 'var(--aqua)'),
  ts: lang('lang-ts', 'var(--blue)'),
  tsx: lang('lang-ts', 'var(--blue)'),
  js: lang('lang-js', 'var(--yellow)'),
  jsx: lang('lang-js', 'var(--yellow)'),
  mjs: lang('lang-js', 'var(--yellow)'),
  py: lang('lang-python', 'var(--yellow)'),
  svelte: lang('lang-svelte', 'var(--orange)'),
  md: lang('lang-markdown', 'var(--fg)'),
  json: lang('lang-json', 'var(--yellow)'),
  xml: lang('code', 'var(--orange)'),
  html: lang('code', 'var(--orange)'),
  sh: lang('terminal', 'var(--green)'),
  toml: lang('sliders', 'var(--grey)'),
  yaml: lang('sliders', 'var(--grey)'),
  yml: lang('sliders', 'var(--grey)'),
};

const PLAIN: FileIcon = { icon: 'file-text', color: 'var(--grey)' };

export const fileIcon = (path: string): FileIcon => {
  const name = path.split('/').at(-1) ?? path;
  const ext = name.includes('.') ? (name.split('.').at(-1) ?? '') : '';

  return BY_EXTENSION[ext.toLowerCase()] ?? PLAIN;
};
