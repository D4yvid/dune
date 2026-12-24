const ZOOMABLE_SELECTOR = '[data-zoomable="true"]';

function isInsideZoomable(target: EventTarget | null): boolean {
  if (!(target instanceof Node)) return false;

  const el = target instanceof Element ? target : target.parentElement;

  return Boolean(el?.closest(ZOOMABLE_SELECTOR));
}

/**
 * Blocks browser pinch-zoom (iOS Safari gesture* events) and trackpad ctrl+wheel
 * pinch while allowing desktop Cmd/Ctrl +/-/0 keyboard zoom and explicit
 * `[data-zoomable="true"]` containers (e.g. photo lightboxes) to handle zoom
 * internally. Avoids a global non-passive touchmove listener so mobile touch
 * and virtual-keyboard input stay on the fast compositor path.
 */
export function attachZoomGuard(target?: Window): () => void {
  const win = target ?? (typeof window !== 'undefined' ? window : undefined);

  if (!win) return () => {};

  const onGesture = (event: Event) => {
    if (isInsideZoomable(event.target)) return;

    event.preventDefault();
  };

  const onWheel = (event: WheelEvent) => {
    if (!event.ctrlKey || isInsideZoomable(event.target)) return;

    event.preventDefault();
  };

  const opts: AddEventListenerOptions = { passive: false };
  win.addEventListener('gesturestart', onGesture, opts);
  win.addEventListener('gesturechange', onGesture, opts);
  win.addEventListener('gestureend', onGesture, opts);
  win.addEventListener('wheel', onWheel, opts);

  return () => {
    win.removeEventListener('gesturestart', onGesture, opts);
    win.removeEventListener('gesturechange', onGesture, opts);
    win.removeEventListener('gestureend', onGesture, opts);
    win.removeEventListener('wheel', onWheel, opts);
  };
}
