import type { TextSize } from './text-size.ts';

/** Icons and the logo are drawn on a 24×24 pixel grid; identicons on 8×8. */
const ICON_GRID = 24;

export const TEXT_PX: Record<TextSize, number> = { default: 16.5, small: 14, tiny: 11 };

/**
 * The CSS size near `target` at which every icon pixel covers a whole number
 * of device pixels (at least one), so icons never blur or wobble. `nearest`
 * may overshoot the target; `fit` never does, for boxes that must fit a parent.
 */
export function snapIconSize(
  target: number,
  dpr: number,
  grid: number = ICON_GRID,
  mode: 'nearest' | 'fit' = 'nearest',
): number {
  const cells = (target * dpr) / grid;
  const devicePerCell = Math.max(1, mode === 'fit' ? Math.floor(cells) : Math.round(cells));

  return (grid * devicePerCell) / dpr;
}

function readRatio(): number {
  return typeof window === 'undefined' ? 1 : window.devicePixelRatio || 1;
}

let ratio = $state(readRatio());

/** Follows the device pixel ratio (zoom, moving the window to another screen). */
function watchRatio(): void {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;

  const query = window.matchMedia(`(resolution: ${ratio}dppx)`);
  query.addEventListener(
    'change',
    () => {
      ratio = readRatio();
      watchRatio();
    },
    { once: true },
  );
}

watchRatio();

export const devicePixels = {
  get ratio(): number {
    return ratio;
  },
};
