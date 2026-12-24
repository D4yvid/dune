# Onboarding (frontend) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A first-login onboarding (Agents, Tools, Languages, Done) on the local adapter, in v9 style.

**Architecture:** Catalog data and preset logic are plain TypeScript in `web/src/lib/onboarding/`. A `setup` adapter (local now, live later) lists the catalog, installs with progress events and persists choices and the current step. Presentational components live in `web/src/lib/components/`; the `/onboarding` route wires them to the adapter.

**Tech Stack:** SvelteKit 3, Svelte 5 runes, Vitest + Testing Library, bun.

**Spec:** `docs/superpowers/specs/2026-12-24-onboarding-design.md` (system: `docs/DESIGN.md` §25.2).

## Global Constraints

- Everything in `web/AGENTS.md` applies: tokens only in components, three text sizes, pixel motion for any animation, TDD, `/__design_kit` demo and `index.ts` export for every component, `bun run verify` before each commit.
- Commit by path under `web/` and `docs/superpowers/`; never stage the backend session's files.
- English UI strings.
- Logos are official SVGs, not pixelated; brand colors only inside `web/static/brands/`.

## Review Focus

1. Turning a preset off keeps items another selected preset still includes.
2. Two installs at once each report their own progress; a failed install can retry.
3. A reload mid-onboarding returns to the same step and choices.
4. A signed-in owner who finished onboarding never sees it again; one who did not is sent to it.
5. A logo file missing for a catalog entry fails a test, not the page.

---

### Task 1: Brand logos and catalog

**Files:** Create `web/scripts/build-brand-logos.ts`, `web/static/brands/{agents,tools,languages}/*.svg`, `web/static/brands/LICENSES.md`, `web/src/lib/onboarding/catalog.ts`, `web/src/lib/onboarding/catalog.test.ts`. Modify `web/package.json` (devDependencies `@lobehub/icons-static-svg`, `devicon`; script `brands`).

**Produces:** `type CatalogItem = { id: string; name: string; description: string; logo: string; kind: 'engine' | 'tool' | 'language' }`, `type Preset = { id: string; name: string; items: string[] }`, `agents`, `tools`, `languages`, `toolPresets`, `languagePresets`.

- [ ] Test: every item's `logo` file exists under `static/`; ids are unique per list; every preset item id exists in its list.
- [ ] Script copies the chosen SVGs (lobehub `*-color.svg` where present, devicon `*-original.svg`) to `static/brands/<kind>/<id>.svg`.
- [ ] Commit `feat(web): add onboarding catalog and brand logos`.

### Task 2: Preset logic

**Files:** `web/src/lib/onboarding/presets.ts` + test.

**Produces:** `presetState(selected: ReadonlySet<string>, preset: Preset): 'on' | 'off' | 'mixed'`, `togglePreset(selected, presets: Preset[], activePresets: ReadonlySet<string>, id: string): { selected: Set<string>; active: Set<string> }`.

- [ ] Tests: on selects all; off removes only items no other active preset has; state is mixed when some are selected.
- [ ] Commit `feat(web): add onboarding preset logic`.

### Task 3: Setup adapter (local)

**Files:** `web/src/lib/adapters/setup.ts` + test; modify `web/src/lib/adapters/index.ts`.

**Produces:** `interface SetupAdapter { state(): OnboardingState; save(state: OnboardingState): void; install(id: string, onProgress: (pct: number) => void): Promise<'installed' | 'failed'> }`, `type OnboardingState = { step: number; done: boolean; installed: string[]; tools: string[]; languages: string[]; toolPresets: string[]; languagePresets: string[] }`, `localSetup(store, timer)`.

- [ ] Tests (fake timers): progress rises to 100 then resolves `installed`; two installs progress independently; state persists across a new adapter on the same store.
- [ ] Commit `feat(web): add the local setup adapter`.

### Task 4: Components

**Files:** `ProgressBar`, `Checkbox`, `OptionRow`, `PresetTile`, `AgentCard`, `StepFooter` in `web/src/lib/components/` with tests; `OnboardingDemo.svelte` in the kit; exports.

- [ ] ProgressBar: `role=progressbar`, value clamped, whole-pixel fill.
- [ ] Checkbox: native `input type=checkbox`, square v9 style, label.
- [ ] OptionRow: checkbox + logo + name + description; whole row toggles.
- [ ] PresetTile: `button` with `aria-pressed` true/false/mixed.
- [ ] AgentCard: logo, name; idle → Install; installing → ProgressBar; installed; failed → Retry.
- [ ] StepFooter: Back (hidden on step 1), Skip, Continue.
- [ ] Commit `feat(web): add onboarding components`.

### Task 5: Route and gating

**Files:** `web/src/routes/onboarding/+page.svelte` + test; steps in `web/src/lib/onboarding/steps/*.svelte`; modify `web/src/routes/+page.svelte`, `web/src/routes/login/+page.svelte`.

- [ ] Tests: step order and Back/Skip/Continue; reload keeps the step; finishing sets `done` and goes home; home sends an unfinished owner to `/onboarding`; login goes to `/onboarding` when not done.
- [ ] Commit `feat(web): add the onboarding flow`.
