/** Step-to-step slide along X (whup style, in pixel motion): forward goes left, back goes right. */
export function slide(travel: 1 | -1, phase: 'in' | 'out'): { axis: 'x'; direction: 1 | -1 } {
  return { axis: 'x', direction: phase === 'in' ? travel : travel === 1 ? -1 : 1 };
}
