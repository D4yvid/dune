import type { IconName } from '../icons/paths.ts';

/** Icon by the first matching word of a tool name (`run_task` → `run`, `codegraph.rename` → `codegraph`). */
const ICON_BY_WORD: Record<string, IconName> = {
  run: 'terminal',
  task: 'terminal',
  shell: 'terminal',
  codegraph: 'circuit-board',
  read: 'file-text',
  file: 'file-text',
  edit: 'pencil',
  write: 'pencil',
  search: 'search',
  grep: 'search',
  web: 'globe',
  fetch: 'globe',
  git: 'git-branch',
  view: 'eye',
};

const FALLBACK_ICON: IconName = 'tools';

function words(name: string): string[] {
  return name
    .split(/[._\-\s]+/)
    .filter(Boolean)
    .map((word) => word.toLowerCase());
}

/** The action part of a namespaced name: `codegraph.rename` → `rename`, `mcp__x__find` → `find`. */
function action(name: string): string {
  const segments = name.split(/\.|__/).filter((segment) => segment.trim() !== '');

  return segments[segments.length - 1] ?? name;
}

/**
 * The readable label and icon for a raw tool name. The label names only the
 * action, never the tool behind it; the icon may still follow the namespace.
 */
export function toolDisplay(name: string): { label: string; icon: IconName } {
  const label = words(action(name))
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join(' ');

  const match = words(name).find((word) => word in ICON_BY_WORD);
  const icon = (match && ICON_BY_WORD[match]) || FALLBACK_ICON;

  return { label, icon };
}
