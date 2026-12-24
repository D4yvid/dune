import type { LocalStore } from './local-store.ts';

/** Onboarding progress and choices (docs/DESIGN.md §25.2). */
export type OnboardingState = {
  /** 0 agents, 1 tools, 2 languages, 3 done. */
  step: number;
  done: boolean;
  /** Installed engine ids. */
  installed: string[];
  tools: string[];
  languages: string[];
  toolPresets: string[];
  languagePresets: string[];
};

export type InstallResult = 'installed' | 'failed';

export interface SetupAdapter {
  state(): OnboardingState;
  save(state: OnboardingState): void;
  /** Installs an engine (`engine.install`), reporting progress from 0 to 100. */
  install(id: string, onProgress: (pct: number) => void): Promise<InstallResult>;
}

export const EMPTY_ONBOARDING: OnboardingState = {
  step: 0,
  done: false,
  installed: [],
  tools: [],
  languages: [],
  toolPresets: [],
  languagePresets: [],
};

const KEY = 'onboarding';
const TICK_MS = 120;
const STEP_PCT = 8;

/** Runs without a daemon: choices live in the local store; installs are simulated. */
export function localSetup(store: LocalStore): SetupAdapter {
  const state = (): OnboardingState => ({
    ...EMPTY_ONBOARDING,
    ...store.get<Partial<OnboardingState>>(KEY),
  });

  const save = (next: OnboardingState) => store.set(KEY, next);

  return {
    state,
    save,
    install(id, onProgress) {
      return new Promise((resolve) => {
        let pct = 0;

        const tick = () => {
          pct = Math.min(100, pct + STEP_PCT);
          onProgress(pct);

          if (pct < 100) {
            setTimeout(tick, TICK_MS);

            return;
          }

          const current = state();

          if (!current.installed.includes(id))
            save({ ...current, installed: [...current.installed, id] });

          resolve('installed');
        };

        setTimeout(tick, TICK_MS);
      });
    },
  };
}
