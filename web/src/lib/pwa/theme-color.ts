/** v9 is dark only: the browser chrome always matches `--bg-dim`. */
export const THEME_COLOR = '#1b1b1b';

export function syncThemeColor(color: string = THEME_COLOR): void {
  if (typeof document === 'undefined') return;

  let meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');

  if (!meta) {
    meta = document.createElement('meta');
    meta.name = 'theme-color';
    document.head.appendChild(meta);
  }

  if (meta.content !== color) {
    meta.content = color;
  }
}
