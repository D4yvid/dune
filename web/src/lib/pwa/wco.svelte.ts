interface WindowControlsOverlayLike extends EventTarget {
  readonly visible: boolean;
  getTitlebarAreaRect(): DOMRect;
}

interface NavigatorWithWco extends Navigator {
  windowControlsOverlay?: WindowControlsOverlayLike;
}

function readInitialWcoVisible(): boolean {
  if (typeof window === 'undefined' || typeof navigator === 'undefined') return false;

  const nav: NavigatorWithWco = navigator;

  if (nav.windowControlsOverlay) return nav.windowControlsOverlay.visible;

  return window.matchMedia('(display-mode: window-controls-overlay)').matches;
}

let wcoVisible = $state(readInitialWcoVisible());
let wcoHeight = $state(0);
let wcoLeft = $state(0);
let wcoRight = $state(0);

/** Reactive Desktop PWA Window Controls Overlay geometry. */
export const wco = {
  get visible(): boolean {
    return wcoVisible;
  },
  get height(): number {
    return wcoHeight;
  },
  get left(): number {
    return wcoLeft;
  },
  get right(): number {
    return wcoRight;
  },
};

function setRootProp(name: string, next: string): void {
  const root = document.documentElement;

  if (root.style.getPropertyValue(name) !== next) {
    root.style.setProperty(name, next);
  }
}

function syncFromOverlay(overlay: WindowControlsOverlayLike): void {
  const rect = overlay.getTitlebarAreaRect();
  wcoVisible = overlay.visible;
  wcoHeight = overlay.visible ? Math.round(rect.height) : 0;
  wcoLeft = overlay.visible ? Math.round(rect.x) : 0;
  wcoRight = overlay.visible ? Math.max(0, Math.round(window.innerWidth - rect.right)) : 0;

  const root = document.documentElement;
  root.dataset.wco = wcoVisible ? 'true' : 'false';
  setRootProp('--pwa-titlebar-height', `${wcoHeight}px`);
  setRootProp('--pwa-titlebar-left', `${wcoLeft}px`);
  setRootProp('--pwa-titlebar-right', `${wcoRight}px`);
}

function clearWco(): void {
  wcoVisible = false;
  wcoHeight = 0;
  wcoLeft = 0;
  wcoRight = 0;

  if (typeof document === 'undefined') return;

  const root = document.documentElement;
  delete root.dataset.wco;
  root.style.removeProperty('--pwa-titlebar-height');
  root.style.removeProperty('--pwa-titlebar-left');
  root.style.removeProperty('--pwa-titlebar-right');
}

export function mountWcoTracker(): () => void {
  if (typeof window === 'undefined' || typeof navigator === 'undefined') {
    return () => {};
  }

  const nav: NavigatorWithWco = navigator;
  const overlay = nav.windowControlsOverlay;

  if (!overlay) return () => {};

  const update = () => syncFromOverlay(overlay);
  update();
  overlay.addEventListener('geometrychange', update);

  return () => {
    overlay.removeEventListener('geometrychange', update);
    clearWco();
  };
}
