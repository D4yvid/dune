import type { Attachment } from 'svelte/attachments';
import { decideAxis, Velocity } from './physics.js';

export type DragState = {
  dx: number;
  clientY: number;
  velocity: number;
};

export type DragOptions = {
  axis?: 'x' | 'y';
  /** Start only when pointer presses within `edge` px of the left edge (axis: 'x'). */
  edge?: number;
  disabled?: () => boolean;
  accepts?: (direction: 1 | -1) => boolean;
  start?: () => void;
  move: (state: DragState) => void;
  end: (state: DragState & { cancelled: boolean }) => void;
};

type PressState = { id: number; x: number; y: number; claimed: boolean };

const SKIP_SELECTOR = 'input, textarea, select, [contenteditable="true"], [data-no-swipe]';
const INTERACTIVE_EDGE_SELECTOR = `${SKIP_SELECTOR}, button, a, [role="button"]`;

let activeOwner: object | null = null;

export function dragging(): boolean {
  return activeOwner !== null;
}

function canStartPress(
  event: PointerEvent,
  el: HTMLElement,
  options: DragOptions,
  vertical: boolean,
): boolean {
  if (event.button !== 0 || options.disabled?.()) return false;

  if (event.target instanceof Element && event.target.closest(SKIP_SELECTOR)) return false;

  if (!vertical && options.edge !== undefined) {
    return event.clientX - el.getBoundingClientRect().left <= options.edge;
  }

  return true;
}

function shouldClaim(
  dx: number,
  dy: number,
  vertical: boolean,
  accepts?: (direction: 1 | -1) => boolean,
): 'claim' | 'wait' | 'reject' {
  const axis = decideAxis(dx, dy, 6);

  if (!axis) return 'wait';

  const wanted = vertical ? 'y' : 'x';
  const travel = vertical ? dy : dx;
  const dir: 1 | -1 = travel >= 0 ? 1 : -1;

  if (axis !== wanted || accepts?.(dir) === false) return 'reject';

  return 'claim';
}

function attachDrag(el: HTMLElement, options: DragOptions): () => void {
  const token = {};
  const vertical = options.axis === 'y';
  const prevTouchAction = el.style.touchAction;
  el.style.touchAction = vertical ? 'pan-x' : 'pan-y';

  let press: PressState | null = null;
  let delta = 0;
  let lastY = 0;
  const velocity = new Velocity();

  const finish = (cancelled: boolean) => {
    if (!press) return;

    const wasClaimed = press.claimed;
    press = null;

    if (activeOwner === token) activeOwner = null;

    if (wasClaimed) options.end({ dx: delta, clientY: lastY, velocity: velocity.get(), cancelled });

    delta = 0;
    velocity.reset();
  };

  const onDown = (event: PointerEvent) => {
    if (press || activeOwner || !canStartPress(event, el, options, vertical)) return;

    press = { id: event.pointerId, x: event.clientX, y: event.clientY, claimed: false };
    lastY = event.clientY;
    velocity.reset();
  };

  const onMove = (event: PointerEvent) => {
    if (!press || event.pointerId !== press.id) return;

    const dx = event.clientX - press.x;
    const dy = event.clientY - press.y;

    if (!press.claimed) {
      const decision = shouldClaim(dx, dy, vertical, options.accepts);

      if (decision !== 'claim') {
        if (decision === 'reject') press = null;

        return;
      }

      press.claimed = true;
      activeOwner = token;
      el.setPointerCapture?.(event.pointerId);
      options.start?.();
    }

    delta = vertical ? dy : dx;
    lastY = event.clientY;
    velocity.push(delta, event.timeStamp);
    options.move({ dx: delta, clientY: lastY, velocity: velocity.get() });
  };

  const onUp = (event: PointerEvent) => {
    if (press && event.pointerId === press.id) finish(false);
  };

  const onCancel = (event: PointerEvent) => {
    if (press && event.pointerId === press.id) finish(true);
  };

  const onEdgeTouchStart = (event: TouchEvent) => {
    if (vertical || options.edge === undefined || options.disabled?.()) return;

    if (event.touches.length !== 1) return;

    const touch = event.touches[0];

    if (!touch) return;

    if (touch.clientX - el.getBoundingClientRect().left > options.edge) return;

    if (event.target instanceof Element && event.target.closest(INTERACTIVE_EDGE_SELECTOR)) return;

    event.preventDefault();
  };

  el.addEventListener('touchstart', onEdgeTouchStart, { passive: false });
  el.addEventListener('pointerdown', onDown);
  el.addEventListener('pointermove', onMove);
  el.addEventListener('pointerup', onUp);
  el.addEventListener('pointercancel', onCancel);

  return () => {
    finish(true);
    el.style.touchAction = prevTouchAction;
    el.removeEventListener('touchstart', onEdgeTouchStart);
    el.removeEventListener('pointerdown', onDown);
    el.removeEventListener('pointermove', onMove);
    el.removeEventListener('pointerup', onUp);
    el.removeEventListener('pointercancel', onCancel);
  };
}

/**
 * Pointer drag Attachment on a single axis (`x` or `y`) without enabling browser
 * pinch-zoom (`touch-action: pan-y` or `pan-x`).
 */
export function drag(options: DragOptions): Attachment<HTMLElement> {
  return (el) => attachDrag(el, options);
}
