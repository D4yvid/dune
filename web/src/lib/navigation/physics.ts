/** Decides whether pointer travel has locked onto the x or y axis past `slop` px. */
export function decideAxis(dx: number, dy: number, slop = 6): 'x' | 'y' | null {
  if (Math.hypot(dx, dy) < slop) return null;

  return Math.abs(dx) >= Math.abs(dy) ? 'x' : 'y';
}

/** Rubber-band damping past `limit` (Apple UIScrollView constant 0.55). */
export function rubberBand(distance: number, limit: number, constant = 0.55): number {
  const sign = distance < 0 ? -1 : 1;
  const abs = Math.abs(distance);

  if (abs <= limit || limit <= 0) return distance;

  const over = abs - limit;
  const damped = (over * constant * limit) / (over * constant + limit);

  return sign * (limit + damped);
}

/** Sliding-window pointer velocity estimator in px/ms. */
export class Velocity {
  private samples: Array<{ pos: number; time: number }> = [];
  private readonly windowMs: number;

  constructor(windowMs = 120) {
    this.windowMs = windowMs;
  }

  push(pos: number, time: number): void {
    this.samples.push({ pos, time });
    const cutoff = time - this.windowMs;
    while (this.samples.length > 2 && (this.samples[0]?.time ?? 0) < cutoff) {
      this.samples.shift();
    }
  }

  get(): number {
    if (this.samples.length < 2) return 0;

    const first = this.samples[0];
    const last = this.samples[this.samples.length - 1];

    if (!first || !last) return 0;

    const dt = last.time - first.time;

    return dt > 0 ? (last.pos - first.pos) / dt : 0;
  }

  reset(): void {
    this.samples = [];
  }
}
