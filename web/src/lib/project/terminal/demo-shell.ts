import type { FileNode } from '../../adapters/workspace.ts';

/** ANSI colors by the theme's names: the shell paints with the terminal's own palette. */
const C = {
  reset: '\x1b[0m',
  green: '\x1b[32m',
  blue: '\x1b[34m',
  aqua: '\x1b[36m',
  grey: '\x1b[90m',
  red: '\x1b[31m',
};

export type ShellContext = { project: string; files: FileNode[]; packages: string[] };

/**
 * A pretend shell for local mode: it edits a line, answers a few commands
 * from the project's local data, and returns what the terminal should print.
 * The real terminal streams a shell from the daemon instead.
 */
export class DemoShell {
  private line = '';
  private cwd: string[] = [];

  constructor(private readonly ctx: ShellContext) {}

  get prompt(): string {
    const where = ['', 'work', this.ctx.project, ...this.cwd].join('/');

    return `${C.green}owner@dune${C.reset}:${C.blue}${where}${C.reset}$ `;
  }

  banner(): string {
    return `${C.grey}dune terminal · local demo · nix: ${this.ctx.packages.join(' ')}${C.reset}\r\n${C.grey}type help${C.reset}\r\n${this.prompt}`;
  }

  /** Feeds keystrokes; returns the text to write back. */
  input(data: string): string {
    let out = '';

    for (const ch of data) out += this.key(ch);

    return out;
  }

  private key(ch: string): string {
    if (ch === '\r') {
      const command = this.line.trim();
      this.line = '';

      return `\r\n${this.run(command)}${this.prompt}`;
    }

    if (ch === '\x7f') {
      if (this.line === '') return '';

      this.line = this.line.slice(0, -1);

      return '\b \b';
    }

    if (ch === '\x03') {
      this.line = '';

      return `^C\r\n${this.prompt}`;
    }

    if (ch < ' ') return '';

    this.line += ch;

    return ch;
  }

  private here(): FileNode[] {
    let nodes = this.ctx.files;

    for (const part of this.cwd) nodes = nodes.find((n) => n.name === part)?.children ?? [];

    return nodes;
  }

  private ls(): string {
    const names = this.here().map((n) => (n.children ? `${C.blue}${n.name}/${C.reset}` : n.name));

    return names.length ? `${names.join('  ')}\r\n` : '';
  }

  private cd(arg = ''): string {
    if (arg === '' || arg === '~') this.cwd = [];
    else if (arg === '..') this.cwd = this.cwd.slice(0, -1);
    else if (this.here().some((n) => n.name === arg && n.children)) this.cwd = [...this.cwd, arg];
    else return `${C.red}cd: no such directory: ${arg}${C.reset}\r\n`;

    return '';
  }

  private run(command: string): string {
    const [name = '', ...args] = command.split(/\s+/);
    const commands: Record<string, () => string> = {
      '': () => '',
      help: () => `${C.aqua}ls cd pwd echo whoami date nix clear${C.reset}\r\n`,
      ls: () => this.ls(),
      cd: () => this.cd(args[0]),
      pwd: () => `${['', 'work', this.ctx.project, ...this.cwd].join('/')}\r\n`,
      echo: () => `${args.join(' ')}\r\n`,
      whoami: () => 'owner\r\n',
      date: () => `${new Date().toString()}\r\n`,
      nix: () => `${this.ctx.packages.map((p) => `${C.green}●${C.reset} ${p}`).join('\r\n')}\r\n`,
      clear: () => '\x1b[2J\x1b[H',
    };

    const handler = commands[name];

    return handler
      ? handler()
      : `${C.red}${name}: not in the local demo${C.reset} ${C.grey}(connect a daemon for a real shell)${C.reset}\r\n`;
  }
}
