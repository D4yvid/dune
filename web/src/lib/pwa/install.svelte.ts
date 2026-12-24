import {
  type DisplayMode,
  detectInstallCapabilities,
  type InstallCapabilities,
  type InstallCapabilityInput,
  type InstallOutcome,
  type PwaPlatform,
} from './capabilities.js';

export {
  type DisplayMode,
  detectInstallCapabilities,
  type InstallCapabilities,
  type InstallCapabilityInput,
  type InstallOutcome,
  type PwaPlatform,
};

interface BeforeInstallPromptEvent extends Event {
  prompt(): Promise<void>;
  readonly userChoice: Promise<{ outcome: 'accepted' | 'dismissed' }>;
}

interface NavigatorWithPwaApis extends Navigator {
  standalone?: boolean;
  install?: () => Promise<void>;
}

const DISMISS_STORAGE_KEY = 'dune:pwa-install-dismissed';

function readDisplayMode(): DisplayMode {
  if (typeof window === 'undefined' || typeof navigator === 'undefined') return 'browser';

  const nav: NavigatorWithPwaApis = navigator;

  if (nav.standalone === true) return 'standalone';

  const modes: DisplayMode[] = [
    'window-controls-overlay',
    'standalone',
    'minimal-ui',
    'fullscreen',
  ];

  for (const mode of modes) {
    if (window.matchMedia(`(display-mode: ${mode})`).matches) return mode;
  }

  return 'browser';
}

function readPlatform(): PwaPlatform {
  if (typeof navigator === 'undefined') return 'desktop';

  const ua = navigator.userAgent;
  const isIos =
    /iPhone|iPad|iPod/.test(ua) ||
    (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);

  if (isIos) return 'ios';

  if (/Android/i.test(ua)) return 'android';

  return 'desktop';
}

function hasPushSupport(): boolean {
  if (typeof window === 'undefined') return false;

  return 'Notification' in window && 'PushManager' in window && 'serviceWorker' in navigator;
}

function hasNavigatorInstallApi(): boolean {
  if (typeof navigator === 'undefined') return false;

  const nav: NavigatorWithPwaApis = navigator;

  return typeof nav.install === 'function';
}

function readDismissed(): boolean {
  if (typeof window === 'undefined') return false;

  try {
    return window.localStorage.getItem(DISMISS_STORAGE_KEY) === '1';
  } catch {
    return false;
  }
}

let displayMode = $state<DisplayMode>('browser');
let platform = $state<PwaPlatform>('desktop');
let deferredPrompt = $state<BeforeInstallPromptEvent | null>(null);
let navigatorInstall = $state(false);
let pushApis = $state(false);
let dismissed = $state(false);

const capabilities = $derived(
  detectInstallCapabilities({
    displayMode,
    platform,
    hasDeferredPrompt: deferredPrompt !== null,
    hasNavigatorInstall: navigatorInstall,
    hasPushApis: pushApis,
  }),
);

/** Reactive Web vs. PWA state and native install prompt trigger. */
export const pwaInstall = {
  get displayMode(): DisplayMode {
    return displayMode;
  },
  get platform(): PwaPlatform {
    return platform;
  },
  get isStandalone(): boolean {
    return capabilities.isStandalone;
  },
  get canPromptInstall(): boolean {
    return capabilities.canPromptInstall;
  },
  get needsManualIosInstall(): boolean {
    return capabilities.needsManualIosInstall;
  },
  get supportsWebPush(): boolean {
    return capabilities.supportsWebPush;
  },
  get dismissed(): boolean {
    return dismissed;
  },
  get shouldShowPrompt(): boolean {
    return !dismissed && capabilities.shouldShowPrompt;
  },
  dismiss(): void {
    dismissed = true;

    if (typeof window === 'undefined') return;

    try {
      window.localStorage.setItem(DISMISS_STORAGE_KEY, '1');
    } catch {
      // Ignore storage restrictions.
    }
  },
  resetDismiss(): void {
    dismissed = false;

    if (typeof window === 'undefined') return;

    try {
      window.localStorage.removeItem(DISMISS_STORAGE_KEY);
    } catch {
      // Ignore storage restrictions.
    }
  },
  async promptInstall(): Promise<InstallOutcome> {
    if (deferredPrompt) {
      const promptEvent = deferredPrompt;
      deferredPrompt = null;
      await promptEvent.prompt();
      const { outcome } = await promptEvent.userChoice;

      return outcome;
    }

    if (typeof navigator !== 'undefined') {
      const nav: NavigatorWithPwaApis = navigator;

      if (typeof nav.install === 'function') {
        try {
          await nav.install();

          return 'accepted';
        } catch {
          return 'dismissed';
        }
      }
    }

    return 'unavailable';
  },
};

export function mountInstallTracker(): () => void {
  if (typeof window === 'undefined') return () => {};

  const sync = () => {
    displayMode = readDisplayMode();
    platform = readPlatform();
    navigatorInstall = hasNavigatorInstallApi();
    pushApis = hasPushSupport();
    dismissed = readDismissed();
  };

  sync();

  const onBeforeInstall = (event: Event) => {
    event.preventDefault();

    if ('prompt' in event && 'userChoice' in event) {
      deferredPrompt = event as BeforeInstallPromptEvent;
    }
  };

  const onAppInstalled = () => {
    deferredPrompt = null;
    sync();
  };

  const standaloneMedia = window.matchMedia('(display-mode: standalone)');
  window.addEventListener('beforeinstallprompt', onBeforeInstall);
  window.addEventListener('appinstalled', onAppInstalled);
  standaloneMedia.addEventListener('change', sync);

  return () => {
    window.removeEventListener('beforeinstallprompt', onBeforeInstall);
    window.removeEventListener('appinstalled', onAppInstalled);
    standaloneMedia.removeEventListener('change', sync);
  };
}
