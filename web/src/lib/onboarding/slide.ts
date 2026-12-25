/** Step-to-step slide along X (whup style, in pixel motion): forward goes left, back goes right; the two steps cross-fade. */
export function slide(
  travel: 1 | -1,
  phase: 'in' | 'out',
): { axis: 'x'; direction: 1 | -1; fade: true } {
  return { axis: 'x', direction: phase === 'in' ? travel : travel === 1 ? -1 : 1, fade: true };
}
