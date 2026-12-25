const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** When a limit resets, as a short relative time: "in 35m", "in 2h", "in 3d", or "now". */
export function resetIn(resetsAt: number, now: number): string {
  const ahead = resetsAt - now;

  if (ahead <= 0) return 'now';

  if (ahead < HOUR) return `in ${Math.round(ahead / MINUTE)}m`;

  return ahead < DAY ? `in ${Math.round(ahead / HOUR)}h` : `in ${Math.round(ahead / DAY)}d`;
}
