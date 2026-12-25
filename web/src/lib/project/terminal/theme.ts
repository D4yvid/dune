import type { ITheme } from '@xterm/xterm';

/**
 * Gruvbox Material for xterm, read from the palette tokens, so the terminal
 * matches the rest of dune (and no color is written twice).
 */
export function gruvboxTheme(token: (name: string) => string): ITheme {
  return {
    background: token('--bg-rail'),
    foreground: token('--fg'),
    cursor: token('--fg-bright'),
    cursorAccent: token('--bg-rail'),
    selectionBackground: token('--bg-purple'),
    black: token('--bg0'),
    red: token('--red'),
    green: token('--green'),
    yellow: token('--yellow'),
    blue: token('--blue'),
    magenta: token('--purple'),
    cyan: token('--aqua'),
    white: token('--fg'),
    brightBlack: token('--grey'),
    brightRed: token('--red'),
    brightGreen: token('--green'),
    brightYellow: token('--yellow'),
    brightBlue: token('--blue'),
    brightMagenta: token('--purple'),
    brightCyan: token('--aqua'),
    brightWhite: token('--fg-bright'),
  };
}
