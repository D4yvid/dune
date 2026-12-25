import type { Conversation } from './conversations.ts';

export type DateLabel = 'Today' | 'Yesterday' | 'Previous 7 days' | 'Older';

const LABELS: DateLabel[] = ['Today', 'Yesterday', 'Previous 7 days', 'Older'];

const dayStart = (time: number) => {
  const date = new Date(time);

  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
};

/** Whole local calendar days between two times (DST-safe: rounds). */
const daysBetween = (from: number, to: number) =>
  Math.round((dayStart(to) - dayStart(from)) / 86_400_000);

function labelFor(time: number, now: number): DateLabel {
  const days = daysBetween(time, now);

  if (days <= 0) return 'Today';

  if (days === 1) return 'Yesterday';

  return days <= 7 ? 'Previous 7 days' : 'Older';
}

/** Groups conversations by local calendar day, keeping their order and leaving out empty groups. */
export function groupByDate(
  items: Conversation[],
  now: number,
): { label: DateLabel; items: Conversation[] }[] {
  const groups = new Map<DateLabel, Conversation[]>();

  for (const item of items) {
    const label = labelFor(item.createdAt, now);
    groups.set(label, [...(groups.get(label) ?? []), item]);
  }

  return LABELS.flatMap((label) => {
    const found = groups.get(label);

    return found ? [{ label, items: found }] : [];
  });
}
