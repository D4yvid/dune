<script lang="ts">
import type { Snippet } from 'svelte';
import {
  type DisplayMode,
  type InstallOutcome,
  type PwaPlatform,
  pwaInstall,
} from './install.svelte.js';

export type PwaInstallPromptState = {
  shouldShow: boolean;
  isStandalone: boolean;
  canPromptInstall: boolean;
  needsManualIosInstall: boolean;
  platform: PwaPlatform;
  displayMode: DisplayMode;
  promptInstall: () => Promise<InstallOutcome>;
  dismiss: () => void;
};

let {
  children,
}: {
  children: Snippet<[PwaInstallPromptState]>;
} = $props();

const state = $derived<PwaInstallPromptState>({
  shouldShow: pwaInstall.shouldShowPrompt,
  isStandalone: pwaInstall.isStandalone,
  canPromptInstall: pwaInstall.canPromptInstall,
  needsManualIosInstall: pwaInstall.needsManualIosInstall,
  platform: pwaInstall.platform,
  displayMode: pwaInstall.displayMode,
  promptInstall: () => pwaInstall.promptInstall(),
  dismiss: () => pwaInstall.dismiss(),
});
</script>

{@render children(state)}
