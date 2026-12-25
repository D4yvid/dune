import type { LocalStore } from './local-store.ts';

/** Onboarding progress and choices (docs/DESIGN.md §25.2). */
export type OnboardingState = {
  /** 0 agents, 1 tools, 2 languages, 3 done. */
  step: number;
  done: boolean;
  /** Installed engine ids. */
  installed: string[];
  /** Engine ids still installing, so a reload can pick them up again. */
  installing: string[];
  tools: string[];
  languages: string[];
  /** The engine the orchestrator runs on, chosen in Settings › Agents. */
  defaultAgent?: string;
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
  installing: [],
  tools: [],
  languages: [],
};

/** The last step (Done). */
const LAST_STEP = 3;

const KEY = 'onboarding';
const TICK_MS = 120;
const STEP_PCT = 8;

const without = (ids: string[], id: string) => ids.filter((other) => other !== id);

/**
 * Runs without a daemon: choices live in the local store; installs are
 * simulated. `fails` makes chosen installs fail, to exercise retry.
 */
export function localSetup(
  store: LocalStore,
  options: { fails?: (id: string) => boolean } = {},
): SetupAdapter {
  const state = (): OnboardingState => {
    const saved = { ...EMPTY_ONBOARDING, ...store.get<Partial<OnboardingState>>(KEY) };
    const step = Number.isFinite(saved.step) ? Math.round(saved.step) : 0;

    return { ...saved, step: Math.max(0, Math.min(LAST_STEP, step)) };
  };

  const save = (next: OnboardingState) => store.set(KEY, next);

  return {
    state,
    save,
    install(id, onProgress) {
      const start = state();

      if (!start.installing.includes(id)) save({ ...start, installing: [...start.installing, id] });

      return new Promise((resolve) => {
        let pct = 0;

        const finish = (result: InstallResult) => {
          const current = state();
          const installed =
            result === 'installed' && !current.installed.includes(id)
              ? [...current.installed, id]
              : current.installed;

          save({ ...current, installed, installing: without(current.installing, id) });
          resolve(result);
        };

        const tick = () => {
          pct = Math.min(100, pct + STEP_PCT);

          if (options.fails?.(id) && pct >= 40) {
            finish('failed');

            return;
          }

          onProgress(pct);

          if (pct < 100) {
            setTimeout(tick, TICK_MS);

            return;
          }

          finish('installed');
        };

        setTimeout(tick, TICK_MS);
      });
    },
  };
}
