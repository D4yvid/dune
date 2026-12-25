import type { WorkItemKind, WorkItemState } from '../../proto/index.ts';

/** The states in the order work flows; the list and the board both follow it. */
export const STATES: WorkItemState[] = [
  'in_progress',
  'review',
  'blocked',
  'ready',
  'backlog',
  'done',
];

export const STATE_LABEL: Record<WorkItemState, string> = {
  backlog: 'Backlog',
  ready: 'Ready',
  in_progress: 'In progress',
  review: 'In review',
  blocked: 'Blocked',
  done: 'Done',
};

/** Each state's palette token. */
export const STATE_COLOR: Record<WorkItemState, string> = {
  backlog: 'var(--grey)',
  ready: 'var(--fg)',
  in_progress: 'var(--yellow)',
  review: 'var(--green)',
  blocked: 'var(--red)',
  done: 'var(--purple)',
};

export const PRIORITY_LABEL = ['No priority', 'Urgent', 'High', 'Medium', 'Low'] as const;

export const KIND_LABEL: Record<WorkItemKind, string> = {
  feature: 'Feature',
  task: 'Task',
  bug: 'Bug',
  finding: 'Finding',
  chore: 'Chore',
};

export const KIND_COLOR: Record<WorkItemKind, string> = {
  feature: 'var(--purple)',
  task: 'var(--blue)',
  bug: 'var(--red)',
  finding: 'var(--orange)',
  chore: 'var(--grey)',
};

export const shortDate = (at: number) =>
  new Date(at).toLocaleDateString([], { month: 'short', day: 'numeric' });

/** How long ago, short: 5m ago, 3h ago, 2d ago. */
export const ago = (at: number, now: number = Date.now()) => {
  const minutes = Math.max(1, Math.round((now - at) / 60_000));

  if (minutes < 60) return `${minutes}m ago`;

  const hours = Math.round(minutes / 60);

  return hours < 48 ? `${hours}h ago` : `${Math.round(hours / 24)}d ago`;
};

/** The labels an item can carry besides its kind, each with its colour. */
export const LABEL_COLOR: Record<string, string> = {
  android: 'var(--green)',
  security: 'var(--red)',
  regression: 'var(--orange)',
  flaky: 'var(--yellow)',
  performance: 'var(--aqua)',
  'needs-design': 'var(--purple)',
};
