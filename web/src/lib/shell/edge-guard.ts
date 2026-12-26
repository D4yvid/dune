/**
 * Mobile browsers go back in history on a swipe from the screen's edge, a page transition the app
 * does not draw. A touch that starts within EDGE pixels of either side is claimed, so the browser
 * never starts that swipe; the app's own back gesture still reads the pointer events. Claiming the
 * touch also swallows its click, so a tap that does not move clicks (or focuses) what it landed on.
 */
const EDGE = 20;
const SLOP = 10;

const TAPPABLE = 'a, button, [role="button"], [role="menuitem"], [role="option"], label, summary';
const FOCUSABLE = 'input, textarea, select, [contenteditable="true"]';

export function installEdgeGuard(win: Window = window): () => void {
  let start: { x: number; y: number; target: EventTarget | null } | null = null;

  const onStart = (event: TouchEvent) => {
    const touch = event.touches[0];

    if (event.touches.length !== 1 || !touch) return;

    if (touch.clientX > EDGE && touch.clientX < win.innerWidth - EDGE) return;

    event.preventDefault();
    start = { x: touch.clientX, y: touch.clientY, target: event.target };
  };

  const onEnd = (event: TouchEvent) => {
    const touch = event.changedTouches[0];
    const begun = start;
    start = null;

    if (!begun || !touch || !(begun.target instanceof Element)) return;

    if (Math.abs(touch.clientX - begun.x) > SLOP || Math.abs(touch.clientY - begun.y) > SLOP)
      return;

    const field = begun.target.closest<HTMLElement>(FOCUSABLE);

    if (field) {
      field.focus();

      return;
    }

    begun.target.closest<HTMLElement>(TAPPABLE)?.click();
  };

  // Capture: a component that stops a touch's propagation must not let the browser's swipe start.
  win.addEventListener('touchstart', onStart, { passive: false, capture: true });
  win.addEventListener('touchend', onEnd, { capture: true });

  return () => {
    win.removeEventListener('touchstart', onStart, { capture: true });
    win.removeEventListener('touchend', onEnd, { capture: true });
  };
}
