import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/svelte';
import { afterEach } from 'vitest';

afterEach(() => cleanup());

/**
 * jsdom has no Web Animations API, which Svelte transitions use. This stub
 * finishes every animation on the next microtask, so outros complete.
 */
if (typeof Element.prototype.animate !== 'function') {
  Object.defineProperty(Element.prototype, 'animate', {
    configurable: true,
    writable: true,
    value() {
      const animation = {
        onfinish: null as null | (() => void),
        oncancel: null,
        currentTime: 0,
        playState: 'finished',
        finished: Promise.resolve(),
        cancel() {},
        finish() {},
        pause() {},
        play() {},
        reverse() {},
        addEventListener() {},
        removeEventListener() {},
      };

      queueMicrotask(() => animation.onfinish?.());

      return animation;
    },
  });
}

/** jsdom has no ResizeObserver, which the bits-ui slider measures its track with. */
if (typeof globalThis.ResizeObserver !== 'function') {
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
}
