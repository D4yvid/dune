const SELECTABLE_SELECTOR = '[data-selectable="true"]';

function isEditableElement(el: Element | null): boolean {
  if (!el) return false;

  const tag = el.tagName;

  if (tag === 'INPUT' || tag === 'TEXTAREA') return true;

  return el instanceof HTMLElement && el.isContentEditable;
}

function findSelectableContainer(node: Node | null): HTMLElement | null {
  if (!node) return null;

  const el = node instanceof Element ? node : node.parentElement;
  const match = el?.closest(SELECTABLE_SELECTOR);

  return match instanceof HTMLElement ? match : null;
}

function selectElementContents(win: Window, el: HTMLElement): void {
  const selection = win.getSelection();

  if (!selection) return;

  const range = win.document.createRange();
  range.selectNodeContents(el);
  selection.removeAllRanges();
  selection.addRange(range);
}

/**
 * Prevents page-wide Cmd/Ctrl+A selection outside editable controls and explicit
 * `[data-selectable="true"]` containers. Pointer/touch selection is disabled
 * natively in CSS (`user-select: none`) with zero JS overhead per keystroke.
 */
export function attachSelectionGuard(target?: Window): () => void {
  const win = target ?? (typeof window !== 'undefined' ? window : undefined);

  if (!win) return () => {};

  const onKeyDown = (event: KeyboardEvent) => {
    if (!(event.metaKey || event.ctrlKey) || event.altKey || event.key.toLowerCase() !== 'a') {
      return;
    }

    const active = win.document.activeElement;

    if (isEditableElement(active)) return;

    const selectable =
      findSelectableContainer(active) ??
      findSelectableContainer(win.getSelection()?.anchorNode ?? null);

    event.preventDefault();

    if (selectable) {
      selectElementContents(win, selectable);
    }
  };

  win.addEventListener('keydown', onKeyDown, true);

  return () => {
    win.removeEventListener('keydown', onKeyDown, true);
  };
}
