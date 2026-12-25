import { workspace } from '../adapters/index.ts';
import type { IconName } from '../icons/paths.ts';
import { toolById } from './tools.ts';

/** How a project page shows in the back menu: its icon, and a name where its heading would not do. */
export function pageLook(path: string): { icon: IconName; label?: string } {
  const [, , projectId = '', kind = '', id = ''] = path.split('/');
  const name = decodeURIComponent(id);

  if (kind === '' || kind === 'inbox') return { icon: 'inbox', label: 'Inbox' };

  if (kind === 'c') {
    const thread = workspace.threads(projectId).find((t) => t.id === name);

    return { icon: thread?.kind === 'direct' ? 'message' : 'hash' };
  }

  if (kind === 'v') {
    return { icon: workspace.views(projectId).find((v) => v.id === name)?.icon ?? 'eye' };
  }

  const fixed: Record<string, IconName> = {
    d: 'file-text',
    w: 'git-pull-request',
    a: 'robot',
    people: 'users',
    settings: 'settings-cog',
  };

  return { icon: kind === 't' ? (toolById(name)?.icon ?? 'tools') : (fixed[kind] ?? 'file-text') };
}
