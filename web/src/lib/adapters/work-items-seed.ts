import type { WorkItemKind, WorkItemState } from '../proto/index.ts';
import type { WorkItemEntry } from './work-items.ts';

/** club-device's work items (invented): priority 1 urgent, 2 high, 3 medium, 4 low, 0 none. */

const DAY = 86_400_000;

type Row = [
  number,
  string,
  WorkItemKind,
  WorkItemState,
  number,
  string | null,
  string,
  number,
  string[]?,
];

const ROWS: Row[] = [
  [
    31,
    'Session token leaks into logcat on link failure',
    'finding',
    'in_progress',
    1,
    'Tony',
    'club-quality',
    0,
  ],
  [
    30,
    'Map LoginManager and TokenStore from the obfuscated APK',
    'task',
    'review',
    2,
    'Tony',
    'club-devs',
    0,
  ],
  [
    29,
    'Pairing code expires before the phone shows it',
    'bug',
    'in_progress',
    2,
    'Mark',
    'club-devs',
    1,
  ],
  [
    28,
    'Outbox drains twice after a reconnect',
    'bug',
    'blocked',
    2,
    'Leo',
    'club-devs',
    1,
    ['CLUB-29'],
  ],
  [
    27,
    'Fuzz the pairing-code parser (12 corpora)',
    'task',
    'in_progress',
    3,
    'Leo',
    'club-quality',
    1,
  ],
  [26, 'Store the session in the Android Keystore', 'feature', 'ready', 2, 'Owen', 'club-devs', 2],
  [25, 'Link a second device to the same account', 'feature', 'ready', 3, 'Hugo', 'club-devs', 3],
  [24, 'Plan v2 for the WhatsApp login flow', 'task', 'review', 2, 'Pearl', 'club-leads', 1],
  [
    23,
    'adb bridge drops the socket after 10 minutes idle',
    'bug',
    'backlog',
    3,
    null,
    'club-devs',
    4,
  ],
  [22, 'Retry failed messages with backoff', 'feature', 'backlog', 3, 'Mark', 'club-devs', 5],
  [21, 'Show delivery receipts in the device log', 'feature', 'backlog', 4, null, 'club-devs', 6],
  [20, 'Pentest the pairing endpoint', 'task', 'backlog', 2, 'Pentest', 'club-quality', 6],
  [
    19,
    'Rename codegraph symbols after the APK update',
    'chore',
    'backlog',
    0,
    null,
    'club-devs',
    8,
  ],
  [18, 'Read receipts arrive before delivery receipts', 'bug', 'backlog', 4, null, 'club-devs', 9],
  [17, 'Bump compileSdk to 36', 'chore', 'backlog', 0, 'Owen', 'club-devs', 10],
  [16, 'Write the release notes for 0.3', 'chore', 'done', 4, 'John', 'club-quality', 2],
  [15, 'Decode the WhatsApp link handshake', 'task', 'done', 2, 'Tony', 'club-devs', 4],
  [14, 'Device shows "linked" after the session expired', 'bug', 'done', 1, 'Mark', 'club-devs', 5],
];

const LABELS_OF: Record<string, string[]> = {
  'CLUB-31': ['security', 'android'],
  'CLUB-30': ['android'],
  'CLUB-28': ['regression'],
  'CLUB-20': ['security'],
  'CLUB-18': ['flaky'],
};

export const clubWorkItems = (now: number): WorkItemEntry[] =>
  ROWS.map(([n, title, kind, state, priority, assignee, team, daysAgo, depends]) => ({
    id: `CLUB-${n}`,
    project_id: 'club-device',
    title,
    kind,
    state,
    priority,
    severity: kind === 'finding' ? 'high' : null,
    creator: 'Pearl',
    assignee,
    team_id: team,
    depends_on: depends ?? [],
    thread_id: null,
    updated_at: now - daysAgo * DAY,
    labels: LABELS_OF[`CLUB-${n}`] ?? [],
  }));
