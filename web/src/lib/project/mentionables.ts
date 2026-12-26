import { agentAdmin, workItems, workspace } from '../adapters/index.ts';
import type { FileNode } from '../adapters/workspace.ts';
import type { Mentionable } from '../components/mentionables.ts';
import { fileIcon } from './source/file-icons.ts';
import { KIND_COLOR, KIND_ICON } from './symbol-tree.ts';
import { terminalsOf } from './terminal/sessions.svelte.ts';

const filesIn = (nodes: FileNode[]): FileNode[] =>
  nodes.flatMap((n) => (n.children ? filesIn(n.children) : [n]));

const folderOf = (path: string) => path.split('/').slice(0, -1).join('/');

/** Every agent, work item, file, doc, view, symbol, machine, terminal, skill and channel of a project. */
export function projectMentionables(projectId: string): Mentionable[] {
  const p = `/p/${projectId}`;
  const source = (file: string, line?: number) =>
    `${p}/t/source?file=${encodeURIComponent(file)}${line ? `#L${line}` : ''}`;

  return [
    ...workspace.agents(projectId).map(
      (a): Mentionable => ({
        kind: 'agent',
        id: agentAdmin.idOf(projectId, a.name),
        label: a.name,
        hints: { name: a.name },
        detail: a.role,
        icon: 'user',
        picture: a.picture,
      }),
    ),
    ...workItems.list(projectId).map(
      (w): Mentionable => ({
        kind: 'work',
        id: w.id,
        label: w.id,
        detail: w.title,
        icon: 'git-pull-request',
        href: `${p}/w/${w.id}`,
      }),
    ),
    ...filesIn(workspace.files(projectId)).map(
      (f): Mentionable => ({
        kind: 'file',
        id: f.path,
        label: f.name,
        detail: folderOf(f.path),
        icon: fileIcon(f.path).icon,
        href: source(f.path),
      }),
    ),
    ...workspace
      .docs(projectId)
      .filter((d) => d.kind !== 'machine')
      .map(
        (d): Mentionable => ({
          kind: 'doc',
          id: d.id,
          label: d.title,
          icon: d.icon,
          href: `${p}/d/${d.id}`,
        }),
      ),
    ...workspace.views(projectId).map(
      (v): Mentionable => ({
        kind: 'view',
        id: v.id,
        label: v.title,
        icon: v.icon,
        href: `${p}/v/${v.id}`,
      }),
    ),
    ...workspace.symbols(projectId).map(
      (s): Mentionable => ({
        kind: 'symbol',
        id: s.name,
        label: s.name,
        detail: s.kind,
        icon: KIND_ICON[s.kind],
        tone: KIND_COLOR[s.kind],
        href: source(s.file, s.line),
        hints: { file_name: s.file.slice(s.file.lastIndexOf('/') + 1), kind: s.kind },
      }),
    ),
    ...workspace.stateMachines(projectId).map(
      (m): Mentionable => ({
        kind: 'machine',
        id: m.id,
        label: m.name,
        icon: 'algorithm',
        href: `${p}/t/state-machines?m=${encodeURIComponent(m.id)}`,
      }),
    ),
    ...workspace.stateMachines(projectId).flatMap((m) =>
      m.states.map(
        (st): Mentionable => ({
          kind: 'state',
          id: `${m.typeName}.${st.name}`,
          label: `${m.typeName}.${st.name}`,
          detail: `${m.name} · ${st.description}`,
          icon: 'circle',
          href: `${p}/t/state-machines?m=${encodeURIComponent(m.id)}`,
        }),
      ),
    ),
    ...terminalsOf(projectId).tabs.map(
      (t): Mentionable => ({
        kind: 'terminal',
        id: t.id,
        label: t.title,
        icon: 'terminal',
        href: `${p}/t/terminal`,
      }),
    ),
    ...workspace.skills(projectId).map(
      (s): Mentionable => ({
        kind: 'skill',
        id: s.name,
        label: s.name,
        detail: s.description,
        icon: 'wand',
        href: `${p}/t/skills`,
      }),
    ),
    ...workspace.threads(projectId).map(
      (t): Mentionable => ({
        kind: 'channel',
        id: t.id,
        label: t.title,
        icon: 'hash',
        href: `${p}/c/${t.id}`,
      }),
    ),
  ];
}
