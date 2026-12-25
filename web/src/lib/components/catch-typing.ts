import { caretToEnd } from './rich-text.ts';

/** Where a key belongs to something else: a field, a menu, a dialog. */
const TAKEN =
  'input, textarea, select, [contenteditable="true"], [data-menu-content], [data-popover-content], [data-select-content], [data-dialog-content], [role="dialog"]';

const OPEN_OVERLAY = '[data-menu-content], [data-dialog-content], [role="dialog"]';

const typed = (event: KeyboardEvent) =>
  event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey && !event.isComposing;

/**
 * A chat's box, on a screen with a keyboard: it takes focus now, and a character typed while
 * nothing else takes the keys goes into it, at the end, through `write`. Returns the cleanup.
 */
export function catchTyping(
  box: HTMLElement,
  write: (text: string) => void,
): (() => void) | undefined {
  if (!matchMedia('(hover: hover)').matches) return undefined;

  box.focus({ preventScroll: true });
  caretToEnd(box);

  const onkey = (event: KeyboardEvent) => {
    const target = event.target instanceof Element ? event.target : null;

    if (
      !typed(event) ||
      event.defaultPrevented ||
      target?.closest(TAKEN) ||
      document.querySelector(OPEN_OVERLAY)
    )
      return;

    event.preventDefault();
    box.focus({ preventScroll: true });
    caretToEnd(box);
    write(event.key);
  };

  window.addEventListener('keydown', onkey);

  return () => window.removeEventListener('keydown', onkey);
}
