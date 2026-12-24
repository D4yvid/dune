export type DisplayMode =
  'browser' | 'standalone' | 'window-controls-overlay' | 'minimal-ui' | 'fullscreen';

export type PwaPlatform = 'ios' | 'android' | 'desktop';
export type InstallOutcome = 'accepted' | 'dismissed' | 'unavailable';

export type InstallCapabilityInput = {
  displayMode: DisplayMode;
  platform: PwaPlatform;
  hasDeferredPrompt: boolean;
  hasNavigatorInstall?: boolean;
  hasPushApis: boolean;
};

export type InstallCapabilities = {
  isStandalone: boolean;
  canPromptInstall: boolean;
  needsManualIosInstall: boolean;
  supportsWebPush: boolean;
  shouldShowPrompt: boolean;
};

const KEYBOARD_MIN_DELTA_PX = 100;

export function detectInstallCapabilities(input: InstallCapabilityInput): InstallCapabilities {
  const isStandalone = input.displayMode !== 'browser';
  const canPromptInstall =
    !isStandalone && (input.hasDeferredPrompt || Boolean(input.hasNavigatorInstall));

  const needsManualIosInstall = !isStandalone && input.platform === 'ios';
  const supportsWebPush = input.hasPushApis && (input.platform !== 'ios' || isStandalone);
  const shouldShowPrompt = !isStandalone && (canPromptInstall || needsManualIosInstall);

  return {
    isStandalone,
    canPromptInstall,
    needsManualIosInstall,
    supportsWebPush,
    shouldShowPrompt,
  };
}

/** Computes keyboard inset from visualViewport dimensions, ignoring sub-100px URL bar jitter. */
export function computeViewportKeyboardHeight(
  innerHeight: number,
  viewportHeight: number,
  offsetTop: number,
): number {
  const delta = Math.round(innerHeight - viewportHeight - offsetTop);

  return delta >= KEYBOARD_MIN_DELTA_PX ? delta : 0;
}
