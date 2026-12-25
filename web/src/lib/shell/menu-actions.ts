import { copyText, type MenuAction, providedActions } from '../components/context-actions.ts';

/**
 * The right click menu's own entries for what was clicked: a link, a text field, selected text,
 * an agent; and the page's (back, reload). What the menu remembers of focus and selection at the
 * click comes back before an entry runs, since opening the menu moves focus.
 */
export type Snapshot = {
  target: Element;
  focus: HTMLElement | null;
  ranges: Range[];
  selected: string;
};

export function snapshot(target: Element): Snapshot {
  const selection = document.getSelection();
  const ranges = selection
    ? Array.from({ length: selection.rangeCount }, (_, i) => selection.getRangeAt(i))
    : [];

  const focus = document.activeElement instanceof HTMLElement ? document.activeElement : null;

  return { target, focus, ranges, selected: selection?.toString() ?? '' };
}

/** Focus and selection as they were at the click. */
export function restore(snap: Snapshot): void {
  snap.focus?.focus({ preventScroll: true });
  const selection = document.getSelection();

  if (!selection || snap.ranges.length === 0) return;

  selection.removeAllRanges();
  for (const range of snap.ranges) selection.addRange(range);
}

const FIELD =
  'input:not([type=checkbox]):not([type=radio]):not([type=range]), textarea, [contenteditable="true"]';

const fieldOf = (target: Element) => target.closest<HTMLElement>(FIELD);

function fieldActions(snap: Snapshot, field: HTMLElement): MenuAction[] {
  const command = (name: string) => () => {
    restore(snap);
    document.execCommand(name);
  };

  const canPaste = window.isSecureContext && navigator.clipboard !== undefined;
  const paste = () => {
    void navigator.clipboard.readText().then((text) => {
      restore(snap);
      document.execCommand('insertText', false, text);
    });
  };

  const selectAll = () => {
    field.focus();
    document.execCommand('selectAll');
  };

  return [
    {
      label: 'Cut',
      icon: 'cut',
      hint: 'Ctrl+X',
      disabled: !snap.selected && !inputSelection(field),
      run: command('cut'),
    },
    {
      label: 'Copy',
      icon: 'copy',
      hint: 'Ctrl+C',
      disabled: !snap.selected && !inputSelection(field),
      run: command('copy'),
    },
    ...(canPaste
      ? [{ label: 'Paste', icon: 'clipboard' as const, hint: 'Ctrl+V', run: paste }]
      : []),
    { label: 'Select all', icon: 'square-cursor', hint: 'Ctrl+A', run: selectAll },
  ];
}

/** Whether an input or textarea has a selection (theirs does not show in the document's). */
function inputSelection(field: HTMLElement): boolean {
  if (!(field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement)) return false;

  try {
    return field.selectionStart !== field.selectionEnd;
  } catch {
    return false;
  }
}

function linkActions(link: HTMLAnchorElement): MenuAction[] {
  return [
    { label: 'Open', icon: 'chevron-right', run: () => link.click() },
    {
      label: 'Open in a new tab',
      icon: 'external-link',
      run: () => window.open(link.href, '_blank', 'noopener'),
    },
    { label: 'Copy link', icon: 'link', run: () => copyText(link.href) },
  ];
}

const AGENT = '[data-agent-card], [data-token^="@"]:not([data-token*=":"])';

/** Every group for a right click on `snap.target`, the most specific first. */
export function menuGroups(snap: Snapshot): MenuAction[][] {
  const { target } = snap;
  const field = fieldOf(target);
  const link = target.closest<HTMLAnchorElement>('a[href]');
  const agent = target.closest<HTMLElement>(AGENT);
  const groups = providedActions(target);

  if (agent) groups.push([{ label: 'Show profile', icon: 'robot', run: () => agent.click() }]);

  if (field) groups.push(fieldActions(snap, field));
  else if (snap.selected)
    groups.push([
      { label: 'Copy', icon: 'copy', hint: 'Ctrl+C', run: () => copyText(snap.selected) },
    ]);

  if (link) groups.push(linkActions(link));

  groups.push([
    { label: 'Back', icon: 'arrow-left', disabled: history.length <= 1, run: () => history.back() },
    { label: 'Reload', icon: 'reload', hint: 'F5', run: () => location.reload() },
  ]);

  return groups;
}
