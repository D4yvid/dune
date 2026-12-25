/** Values the date and time picker reads and writes: '2026-12-25' or '2026-12-25T14:30'. */
export type Moment = { date: string; hours: number; minutes: number };

export const pad = (n: number) => String(n).padStart(2, '0');

export function readMoment(value: string): Moment | null {
  const match = /^(\d{4}-\d{2}-\d{2})(?:T(\d{2}):(\d{2}))?$/.exec(value);

  if (!match) return null;

  return { date: match[1] ?? '', hours: Number(match[2] ?? 0), minutes: Number(match[3] ?? 0) };
}

export function writeMoment(m: Moment, withTime: boolean): string {
  return withTime ? `${m.date}T${pad(m.hours)}:${pad(m.minutes)}` : m.date;
}

/** 'Friday, 25 December 2026'. */
export function longDate(iso: string): string {
  return new Date(`${iso}T12:00:00`).toLocaleDateString([], {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    year: 'numeric',
  });
}

/** 'Fri, 25 Dec' plus ' · 14:30' when the time counts. */
export function shortMoment(m: Moment, withTime: boolean): string {
  const day = new Date(`${m.date}T12:00:00`).toLocaleDateString([], {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
  });

  return withTime ? `${day} · ${pad(m.hours)}:${pad(m.minutes)}` : day;
}

/** Steps a value round its range: 23 + 1 hours is 0. */
export const wrap = (n: number, size: number) => ((n % size) + size) % size;
