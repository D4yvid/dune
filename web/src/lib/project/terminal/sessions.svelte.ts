import type { FitAddon } from '@xterm/addon-fit';
import type { Terminal } from '@xterm/xterm';
import { projectSettings, workspace } from '../../adapters/index.ts';
import { DemoShell } from './demo-shell.ts';
import { gruvboxTheme } from './theme.ts';

/**
 * Open terminals live here, not in the page: leaving the Terminal page keeps
 * every shell (its xterm and scrollback) and coming back re-attaches it.
 */
export type TerminalTab = { id: string; title: string };
type ProjectTerminals = { tabs: TerminalTab[]; active: string; next: number };
type Session = { term: Terminal; fit: FitAddon; element: HTMLElement };

const byProject = $state<Record<string, ProjectTerminals>>({});
const sessions = new Map<string, Session>();

const key = (projectId: string, tabId: string) => `${projectId}/${tabId}`;

export function terminalsOf(projectId: string): ProjectTerminals {
  return byProject[projectId] ?? { tabs: [], active: '', next: 1 };
}

export function openTerminal(projectId: string): void {
  const current = terminalsOf(projectId);
  const tab = { id: `t${current.next}`, title: `shell ${current.next}` };
  byProject[projectId] = { tabs: [...current.tabs, tab], active: tab.id, next: current.next + 1 };
}

export function selectTerminal(projectId: string, tabId: string): void {
  byProject[projectId] = { ...terminalsOf(projectId), active: tabId };
}

export function closeTerminal(projectId: string, tabId: string): void {
  const current = terminalsOf(projectId);
  const index = current.tabs.findIndex((t) => t.id === tabId);
  const tabs = current.tabs.filter((t) => t.id !== tabId);
  const active =
    current.active === tabId ? ((tabs[index] ?? tabs[index - 1])?.id ?? '') : current.active;

  sessions.get(key(projectId, tabId))?.term.dispose();
  sessions.delete(key(projectId, tabId));
  byProject[projectId] = { ...current, tabs, active };
}

async function create(projectId: string, style: CSSStyleDeclaration): Promise<Session> {
  const [{ Terminal }, { FitAddon }] = await Promise.all([
    import('@xterm/xterm'),
    import('@xterm/addon-fit'),
  ]);

  await document.fonts?.ready;

  const token = (name: string) => style.getPropertyValue(name).trim();
  const term = new Terminal({
    theme: gruvboxTheme(token),
    fontFamily: token('--font-mono'),
    fontSize: Math.round(Number.parseFloat(token('--text')) || 16),
    cursorStyle: 'block',
    scrollback: 5000,
  });

  const fit = new FitAddon();
  const shell = new DemoShell({
    project: projectId,
    files: workspace.files(projectId),
    packages: projectSettings.get(projectId).nixPackages.split(/\s+/).filter(Boolean),
  });

  const element = document.createElement('div');
  element.className = 'xterm-host';

  term.loadAddon(fit);
  term.onData((data) => term.write(shell.input(data)));
  term.write(shell.banner());

  return { term, fit, element };
}

/** Puts the tab's terminal into `host` (making it the first time); returns the detach. */
export async function attachTerminal(
  projectId: string,
  tabId: string,
  host: HTMLElement,
): Promise<() => void> {
  const id = key(projectId, tabId);
  let session = sessions.get(id);

  if (!session) {
    session = await create(projectId, getComputedStyle(host));
    sessions.set(id, session);
    host.append(session.element);
    session.term.open(session.element);
  } else {
    host.append(session.element);
  }

  const { fit, term, element } = session;
  const resize = new ResizeObserver(() => fit.fit());
  resize.observe(host);
  fit.fit();
  term.focus();

  return () => {
    resize.disconnect();
    element.remove();
  };
}
