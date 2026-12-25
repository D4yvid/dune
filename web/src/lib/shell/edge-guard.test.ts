import { afterEach, expect, test, vi } from 'vitest';
import { installEdgeGuard } from './edge-guard.ts';

let stop = () => {};

afterEach(() => stop());

const touch = (type: string, target: Element, x: number) => {
  // jsdom has no Touch constructor; a plain object with every Touch field stands in.
  const point: Touch = {
    identifier: 1,
    target,
    clientX: x,
    clientY: 100,
    pageX: x,
    pageY: 100,
    screenX: x,
    screenY: 100,
    radiusX: 1,
    radiusY: 1,
    rotationAngle: 0,
    force: 1,
  };

  const event = new TouchEvent(type, {
    bubbles: true,
    cancelable: true,
    touches: type === 'touchend' ? [] : [point],
    changedTouches: [point],
  });

  target.dispatchEvent(event);

  return event;
};

test('a touch at the edge is claimed, and a tap there still clicks what it landed on', () => {
  stop = installEdgeGuard();
  const link = document.createElement('a');
  const onclick = vi.fn((e: Event) => e.preventDefault());

  link.href = '#x';
  link.addEventListener('click', onclick);
  document.body.append(link);

  expect(touch('touchstart', link, 5).defaultPrevented).toBe(true);
  touch('touchend', link, 6);
  expect(onclick).toHaveBeenCalledOnce();

  expect(touch('touchstart', link, 200).defaultPrevented).toBe(false);
  link.remove();
});
