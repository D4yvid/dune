import { sourceFiles, workItems, workspace } from '../../adapters/index.ts';
import { movesOf, type StateMachine } from '../../adapters/state-machines.ts';
import { plainDirectives } from '../../components/directives.ts';
import type { Mentionable } from '../../components/mentionables.ts';

/** A few lines of a file around `line` (1-based), numbered, the line itself marked. */
export type CodeWindow = { path: string; first: number; lines: string[]; mark: number | null };

const AROUND = 2;
const LENGTH = 8;

export function codeWindow(
  projectId: string,
  path: string,
  line: number | null,
): CodeWindow | null {
  const text = sourceFiles.read(projectId, path);

  if (text === undefined) return null;

  const all = text.split('\n');
  const first = Math.max(1, (line ?? 1) - AROUND);

  return { path, first, lines: all.slice(first - 1, first - 1 + LENGTH), mark: line };
}

/** Where a symbol or a file mention points in the code. */
export function codeOf(projectId: string, m: Mentionable): CodeWindow | null {
  if (m.kind === 'file') return codeWindow(projectId, m.id, null);

  const symbol = workspace.symbols(projectId).find((s) => s.name === m.id);

  return symbol ? codeWindow(projectId, symbol.file, symbol.line) : null;
}

export type ChannelLine = { author: string; text: string; at: number };

/** A channel's last three messages, as plain one-line text. */
export function channelTail(projectId: string, m: Mentionable): ChannelLine[] {
  const thread = workspace.threads(projectId).find((t) => t.id === m.id || t.title === m.id);

  if (!thread) return [];

  return workspace
    .messages(thread.id)
    .slice(-3)
    .map((message) => ({
      author: message.author === 'owner' ? 'You' : message.author,
      at: message.at,
      text: plainDirectives(
        message.parts
          .map((p) =>
            p.kind === 'text'
              ? p.text
              : p.kind === 'mention'
                ? `@${p.agent}`
                : p.kind === 'tool_call'
                  ? `⟨${p.name}⟩`
                  : '',
          )
          .join(''),
      ),
    }));
}

export const machineOf = (projectId: string, id: string): StateMachine | undefined =>
  workspace.stateMachines(projectId).find((m) => m.id === id);

/** A state (`Type.state`), its machine, and where it can go from and come in from. */
export function stateOf(projectId: string, id: string) {
  const dot = id.lastIndexOf('.');
  const machine = workspace.stateMachines(projectId).find((m) => m.typeName === id.slice(0, dot));
  const state = machine?.states.find((s) => s.name === id.slice(dot + 1));

  if (!machine || !state) return null;

  const moves = movesOf(machine);

  return {
    machine,
    state,
    from: [...new Set(moves.filter((mv) => mv.to === state.name).map((mv) => mv.from))],
    to: [...new Set(moves.filter((mv) => mv.from === state.name).map((mv) => mv.to))],
  };
}

export const workItemOf = (projectId: string, id: string) =>
  workItems.list(projectId).find((w) => w.id === id);

/** A doc's opening, without markdown marks, for a few lines of preview. */
export function docOpening(projectId: string, id: string): string {
  const doc = workspace.docs(projectId).find((d) => d.id === id);

  return plainDirectives(doc?.markdown ?? '')
    .split('\n')
    .map((line) => line.replace(/^#+\s*|^[-*]\s+|[*_`]/g, '').trim())
    .filter(Boolean)
    .slice(0, 4)
    .join('\n');
}

export const skillOf = (projectId: string, name: string) =>
  workspace.skills(projectId).find((s) => s.name === name);
