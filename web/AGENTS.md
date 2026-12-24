# Frontend rules (`web/`)

`web/` is the dune SvelteKit PWA (static SPA, served by the daemon). The root `AGENTS.md` rules apply. These rules add to them.

## 1. Design

1. The design is mockup v9 (`docs/design/reference/main-screen-v9.html`), fixed. Do not change the layout or the visual language without the owner.
2. Style with the tokens in `src/lib/styles/tokens.css` only. Do not write hex or rgb colors in components.
3. Keep square corners, the Scientifica font, the purple focus ring and the 2px left-border accents.
4. Use pixelarticons through `Icon.svelte` only. Do not add another icon set.

## 2. Data

1. Send all data calls through typed adapters in `src/lib/adapters/`. Do not open the WebSocket or call `fetch('/v1/...')` from routes or components.
2. Give every adapter a live implementation (the daemon) and a local implementation (data in the browser: `local-store.ts` now, IndexedDB for large data), so the UI can be built and tested without the backend. Local is the default until a feature is wired; `VITE_DUNE_ADAPTER=live` switches to the daemon. The demo password is `dune-demo`.
3. Use the generated types in `src/lib/proto/`. Do not edit them; regenerate them from `dune-proto`.

## 3. Svelte 5 lifecycle

1. Use `onMount(() => { ...; return cleanup; })` for one-time DOM, listener and tracker setup.
2. Do not call helpers that read or write `$state` inside `$effect()` during mount or teardown. Wrap such a call in `untrack(...)` if it must run in an effect.

## 4. PWA and performance

1. Do not set `position: fixed` on `html` or `body`. Lock root scroll only under `html[data-pwa-root]`.
2. Do not attach global non-passive `touchmove` listeners or global `selectstart` listeners.
3. Do not write CSS custom properties on `document.documentElement` without an equality guard. Batch `visualViewport` updates in `requestAnimationFrame`.
4. Animate in pixels: sample every animation at 30fps, snap positions to whole pixels and hold each frame (`src/lib/motion/pixel.ts`: `pixelAnimate`, `pixelKeyframes`, `steppedEasing`, `poseCss`). Never tween through fractional positions, never blur. Animate only `transform` and `opacity`. Use `axisTransition`, `durations`, `easings` and `springs` from `src/lib/navigation/motion.ts`. Respect `reducedMotion()`.
5. Apply `will-change` only to active transitions and gesture layers.
6. Keep touch targets at least 44 × 44 px on coarse pointers (`touch-targets.css`) and input font sizes at least 16 px.
7. Before you add or change an HTML, CSS, DOM, form or PWA feature, search for the Baseline browser API first: `npx -y modern-web-guidance@latest search "<query>"`. Prefer native `<dialog>`, `popover` and CSS over JavaScript polyfills.
8. Never cache or intercept `/v1/*` in the service worker.

## 5. Components

1. Put presentational components in `src/lib/components/`. They do not import `$app/*`, `src/lib/pwa/` or `src/lib/navigation/` (checked by dependency-cruiser).
2. Use `bits-ui` (headless) for overlays and complex interactive primitives (hover cards, popovers, menus, dialogs). Do not hand-roll focus traps or roving tabindex.
3. Write the test first: Vitest + `@testing-library/svelte`, next to the component, covering rendering, interaction and accessibility attributes.
4. Add every component to the `/__design_kit` page with v9 sample data.
5. Export every component from `src/lib/components/index.ts`.

## 6. Verification

Run `bun run verify` in `web/` (lint, format, architecture, dead code, types, tests, build). `scripts/verify.sh` runs it too. Use `bun` as the package manager.
