import { computeViewportKeyboardHeight } from './capabilities.js';

export { computeViewportKeyboardHeight };

function isStandalonePwa(): boolean {
  const nav = navigator as { standalone?: boolean };

  return Boolean(
    window.matchMedia?.('(display-mode: standalone)').matches || nav.standalone === true,
  );
}

interface VirtualKeyboardLike extends EventTarget {
  overlaysContent: boolean;
  boundingRect: DOMRectReadOnly;
}

interface NavigatorWithVirtualKeyboard extends Navigator {
  virtualKeyboard?: VirtualKeyboardLike;
}

let kbHeight = $state(0);

/** Reactive virtual keyboard state (height in px, open flag). */
export const keyboard = {
  get height(): number {
    return kbHeight;
  },
  get open(): boolean {
    return kbHeight > 0;
  },
};

function writeHeight(px: number, force = false): void {
  const next = Math.max(0, Math.round(px));

  if (!force && next === kbHeight) return;

  kbHeight = next;

  if (typeof document === 'undefined') return;

  document.documentElement.style.setProperty('--pwa-kb-height', `${kbHeight}px`);
  document.documentElement.dataset.keyboardOpen = kbHeight > 0 ? 'true' : 'false';
}

function clearHeight(): void {
  kbHeight = 0;

  if (typeof document === 'undefined') return;

  document.documentElement.style.removeProperty('--pwa-kb-height');
  delete document.documentElement.dataset.keyboardOpen;
}

/**
 * Tracks virtual keyboard height via the VirtualKeyboard API (with overlaysContent)
 * or falls back to window.visualViewport resize on iOS Safari without thrashing
 * layout or fighting caret scroll on every keystroke.
 */
export function mountKeyboardTracker(): () => void {
  if (typeof window === 'undefined' || typeof navigator === 'undefined') {
    return () => {};
  }

  if (!isStandalonePwa()) {
    clearHeight();

    return () => {};
  }

  const nav: NavigatorWithVirtualKeyboard = navigator;

  if (nav.virtualKeyboard) {
    const vk = nav.virtualKeyboard;
    vk.overlaysContent = true;
    const onChange = () => writeHeight(vk.boundingRect.height);
    writeHeight(vk.boundingRect.height, true);
    vk.addEventListener('geometrychange', onChange);

    return () => {
      vk.removeEventListener('geometrychange', onChange);
      clearHeight();
    };
  }

  const vv = window.visualViewport;

  if (!vv) return () => {};

  let rafId = 0;
  const sync = (force = false) => {
    const next = computeViewportKeyboardHeight(window.innerHeight, vv.height, vv.offsetTop);
    writeHeight(next, force);
  };

  const onResize = () => {
    if (rafId) return;

    rafId = window.requestAnimationFrame(() => {
      rafId = 0;
      sync();
    });
  };

  sync(true);
  vv.addEventListener('resize', onResize);

  return () => {
    if (rafId) window.cancelAnimationFrame(rafId);

    vv.removeEventListener('resize', onResize);
    clearHeight();
  };
}
