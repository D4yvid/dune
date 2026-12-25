/**
 * Overlay scrollbars: the native ones take no room (hidden in base.css),
 * and one thin square thumb per axis floats over whatever is scrolling.
 * The thumb moves in whole pixels at 30fps, like every animation in the
 * app, shows while something scrolls or is dragged, and fades out in
 * steps once it stops. Drag the thumb to scroll.
 */

const FRAME = 1000 / 30;
const HIDE_AFTER = 900;
const THICK = 6;
const INSET = 2;
const MIN = 24;

type Axis = 'y' | 'x';
type Drag = { axis: Axis; from: number; scroll: number; ratio: number };

/**
 * Whether the element really scrolls along the axis: content past its box by more than a rounding
 * pixel, and an overflow that lets it scroll (hidden or clip on that axis never shows a thumb).
 */
const scrollable = (el: HTMLElement, axis: Axis) => {
  const overflow = getComputedStyle(el)[axis === 'y' ? 'overflowY' : 'overflowX'];

  if (overflow === 'hidden' || overflow === 'clip' || overflow === 'visible') return false;

  return axis === 'y' ? el.scrollHeight > el.clientHeight + 1 : el.scrollWidth > el.clientWidth + 1;
};

/** Length and offset of a thumb along a track of `track` px, both whole pixels. */
function thumbOf(track: number, content: number, scrolled: number) {
  const length = Math.max(MIN, Math.round((track * track) / content));
  const room = content - track;
  const offset = room > 0 ? Math.round(((track - length) * scrolled) / room) : 0;

  return { length, offset, ratio: room / Math.max(1, track - length) };
}

export function installOverlayScrollbars(doc: Document = document): () => void {
  const layer = doc.createElement('div');
  layer.className = 'overlay-scrollbars';
  layer.setAttribute('aria-hidden', 'true');
  const thumbs: Record<Axis, HTMLDivElement> = {
    y: doc.createElement('div'),
    x: doc.createElement('div'),
  };

  for (const [axis, el] of Object.entries(thumbs)) {
    el.className = `overlay-thumb overlay-thumb-${axis}`;
    layer.append(el);
  }
  doc.body.append(layer);

  let target: HTMLElement | null = null;
  let drag: Drag | null = null;
  let hideTimer = 0;
  let frameTimer = 0;
  let last = 0;
  const ratios: Record<Axis, number> = { y: 1, x: 1 };

  const paintAxis = (axis: Axis, el: HTMLElement, rect: DOMRect) => {
    const thumb = thumbs[axis];

    if (!scrollable(el, axis)) {
      thumb.hidden = true;

      return;
    }

    const y = axis === 'y';
    const t = y
      ? thumbOf(el.clientHeight, el.scrollHeight, el.scrollTop)
      : thumbOf(el.clientWidth, el.scrollWidth, el.scrollLeft);

    ratios[axis] = t.ratio;
    thumb.hidden = false;
    thumb.style.width = `${y ? THICK : t.length}px`;
    thumb.style.height = `${y ? t.length : THICK}px`;
    const left = Math.round(y ? rect.left + el.clientWidth - THICK - INSET : rect.left + t.offset);
    const top = Math.round(y ? rect.top + t.offset : rect.top + el.clientHeight - THICK - INSET);
    thumb.style.transform = `translate(${left}px, ${top}px)`;
  };

  const paint = () => {
    last = performance.now();
    frameTimer = 0;

    if (!target?.isConnected) return hide();

    const rect = target.getBoundingClientRect();
    paintAxis('y', target, rect);
    paintAxis('x', target, rect);
  };

  /** At most one paint per 30fps frame: the thumb holds, then jumps a whole step. */
  const schedule = () => {
    if (frameTimer) return;

    frameTimer = window.setTimeout(
      () => requestAnimationFrame(paint),
      Math.max(0, FRAME - (performance.now() - last)),
    );
  };

  const hide = () => {
    if (drag) return;

    layer.dataset.visible = 'false';
  };

  const show = () => {
    layer.dataset.visible = 'true';
    window.clearTimeout(hideTimer);
    hideTimer = window.setTimeout(hide, HIDE_AFTER);
  };

  const onScroll = (event: Event) => {
    const el = event.target === doc ? doc.scrollingElement : event.target;

    // xterm draws its own scrollbar.
    if (!(el instanceof HTMLElement) || el.closest('.xterm')) return;

    target = el;
    show();
    schedule();
  };

  const onDown = (event: PointerEvent) => {
    const axis = (Object.keys(thumbs) as Axis[]).find((a) => thumbs[a] === event.target);

    if (!axis || !target) return;

    event.preventDefault();
    thumbs[axis].setPointerCapture(event.pointerId);
    drag = {
      axis,
      from: axis === 'y' ? event.clientY : event.clientX,
      scroll: axis === 'y' ? target.scrollTop : target.scrollLeft,
      ratio: ratios[axis],
    };

    layer.dataset.dragging = 'true';
  };

  const onMove = (event: PointerEvent) => {
    if (!drag || !target) return;

    const delta = (drag.axis === 'y' ? event.clientY : event.clientX) - drag.from;

    if (drag.axis === 'y') target.scrollTop = drag.scroll + delta * drag.ratio;
    else target.scrollLeft = drag.scroll + delta * drag.ratio;
  };

  const onUp = () => {
    drag = null;
    delete layer.dataset.dragging;
    show();
  };

  doc.addEventListener('scroll', onScroll, { capture: true, passive: true });
  layer.addEventListener('pointerdown', onDown);
  layer.addEventListener('pointermove', onMove);
  layer.addEventListener('pointerup', onUp);
  layer.addEventListener('pointercancel', onUp);
  // Keep it up while the pointer rests on a thumb.
  layer.addEventListener('pointerover', show);

  return () => {
    doc.removeEventListener('scroll', onScroll, { capture: true });
    window.clearTimeout(hideTimer);
    window.clearTimeout(frameTimer);
    layer.remove();
  };
}
