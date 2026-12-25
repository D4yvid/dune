/**
 * The log book's fixed markdown format, one event per line under its day:
 *
 *   # Log book
 *
 *   ## 2026-12-24
 *   - 16:30 · Tony · rename · Renamed the login classes in the graph (31 refs).
 *
 * Days are ISO dates, newest first; each event is `- HH:MM · agent · kind · what happened`.
 * Lines that do not match are kept out of the timeline.
 */
export type LogEvent = { day: string; time: string; agent: string; kind: string; text: string };

const DAY = /^##\s+(\d{4}-\d{2}-\d{2})\s*$/;
const EVENT = /^-\s+(\d{2}:\d{2})\s+·\s+([^·]+?)\s+·\s+([^·]+?)\s+·\s+(.+)$/;

export function parseLogbook(markdown: string): LogEvent[] {
  const events: LogEvent[] = [];
  let day = '';

  for (const line of markdown.split('\n')) {
    const heading = DAY.exec(line.trim());

    if (heading) {
      day = heading[1] ?? '';
      continue;
    }

    const event = EVENT.exec(line.trim());

    if (event && day) {
      const [, time = '', agent = '', kind = '', text = ''] = event;
      events.push({ day, time, agent, kind, text });
    }
  }

  return events.sort((a, b) => `${b.day} ${b.time}`.localeCompare(`${a.day} ${a.time}`));
}

export type LogFilter = { query: string; day: string; agent: string; kind: string };

/** Events matching every filter set ('' means any) and the query in agent, kind or text. */
export function filterLog(events: LogEvent[], filter: LogFilter): LogEvent[] {
  const needle = filter.query.trim().toLowerCase();
  const matches = (e: LogEvent) => `${e.agent} ${e.kind} ${e.text}`.toLowerCase().includes(needle);

  return events.filter(
    (e) =>
      (!filter.day || e.day === filter.day) &&
      (!filter.agent || e.agent === filter.agent) &&
      (!filter.kind || e.kind === filter.kind) &&
      matches(e),
  );
}
