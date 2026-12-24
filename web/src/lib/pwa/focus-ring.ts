/**
 * Shows the focus ring only for keyboard navigation: Tab sets
 * `html[data-focus-ring]`, any pointer press clears it. Clicking a button or
 * tapping a field never lights the ring, even where the browser would.
 */
export function attachFocusRing(): () => void {
  const root = document.documentElement;

  const set = (on: boolean) => {
    if (root.hasAttribute('data-focus-ring') === on) return;

    if (on) root.setAttribute('data-focus-ring', '');
    else root.removeAttribute('data-focus-ring');
  };

  const onKey = (event: KeyboardEvent) => {
    if (event.key === 'Tab') set(true);
  };

  const onPointer = () => set(false);

  document.addEventListener('keydown', onKey, { capture: true, passive: true });
  document.addEventListener('pointerdown', onPointer, { capture: true, passive: true });

  return () => {
    document.removeEventListener('keydown', onKey, { capture: true });
    document.removeEventListener('pointerdown', onPointer, { capture: true });
    set(false);
  };
}
