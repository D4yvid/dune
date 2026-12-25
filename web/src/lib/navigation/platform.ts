interface NavigatorWithStandalone extends Navigator {
  standalone?: boolean;
}

export type PlatformEnv = {
  standalone: boolean;
  ios: boolean;
};

function readPlatformEnv(): PlatformEnv {
  if (typeof window === 'undefined' || typeof navigator === 'undefined') {
    return { standalone: false, ios: false };
  }

  const nav: NavigatorWithStandalone = navigator;
  const standalone =
    window.matchMedia('(display-mode: standalone)').matches || nav.standalone === true;

  const ios =
    /iPhone|iPad|iPod/.test(navigator.userAgent) ||
    (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);

  return { standalone, ios };
}

export function isIos(env?: PlatformEnv): boolean {
  return (env ?? readPlatformEnv()).ios;
}

/**
 * True when the platform manages history-based native back (Android system back, desktop).
 * False on iOS (Safari and standalone PWA), where browser history is disabled so iOS's
 * native edge-swipe never fires and ViewStack owns the interactive swipe-back gesture.
 */
export function hasNativeBack(env?: PlatformEnv): boolean {
  const { ios } = env ?? readPlatformEnv();

  return !ios;
}

const SLID_WINDOW_MS = 400;
const OWN_BACK_WINDOW_MS = 1000;

/**
 * Tracks whether the latest history pop was driven by iOS's native edge-swipe
 * so ViewStack and AppShell skip their own pop animation and avoid double motion.
 */
export function backSlides() {
  let ownBackAt = Number.NEGATIVE_INFINITY;
  let browserSlidAt = Number.NEGATIVE_INFINITY;
  let clearTimer: ReturnType<typeof setTimeout> | null = null;

  function markDocumentBack(): void {
    if (typeof document === 'undefined') return;

    const root = document.documentElement;

    if (root.dataset.iosBack !== 'true') {
      root.dataset.iosBack = 'true';
    }

    if (clearTimer !== null) clearTimeout(clearTimer);

    clearTimer = setTimeout(() => {
      delete root.dataset.iosBack;
      clearTimer = null;
    }, SLID_WINDOW_MS);
  }

  function clearDocumentBack(): void {
    if (clearTimer !== null) {
      clearTimeout(clearTimer);
      clearTimer = null;
    }

    if (typeof document !== 'undefined') {
      delete document.documentElement.dataset.iosBack;
    }
  }

  return {
    ownBack(time = performance.now()): void {
      ownBackAt = time;
      browserSlidAt = Number.NEGATIVE_INFINITY;
      clearDocumentBack();
    },
    popped(time = performance.now(), env = readPlatformEnv()): void {
      const isOwn = time - ownBackAt < OWN_BACK_WINDOW_MS;

      if (!isOwn && env.ios) {
        browserSlidAt = time;
        markDocumentBack();
      }

      ownBackAt = Number.NEGATIVE_INFINITY;
    },
    slidByBrowser(time = performance.now()): boolean {
      return time - browserSlidAt < SLID_WINDOW_MS;
    },
  };
}

export const backSlide = backSlides();

if (typeof window !== 'undefined') {
  window.addEventListener('popstate', () => backSlide.popped(performance.now()), true);
}
