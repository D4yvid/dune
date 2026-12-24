# Web Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A SvelteKit PWA in `web/` with the v9 tokens, font, icons, the PWA layer ported from whup, and the small v9 components shown in a `/kit` gallery.

**Architecture:** Static SPA (`adapter-static`, fallback `index.html`). Plain CSS: global token and base stylesheets plus scoped component styles. The whup `pwa/` and `navigation/` modules are copied and restyled; their pure logic keeps its unit tests. Components are tested with Vitest + Testing Library (jsdom).

**Tech Stack:** bun 1.4, SvelteKit 3.7, Svelte 5.63 (runes), Vite 8.4, `@sveltejs/adapter-static` 4, TypeScript 7 (already in `web/`), svelte-check 4.8, Vitest 5, `@testing-library/svelte` 5, jsdom 31, Biome 2.6, ESLint 10 + `@stylistic/eslint-plugin` 6 + `typescript-eslint` 8 + `svelte-eslint-parser` 1, knip 6, pixelarticons 2.4, `@resvg/resvg-js` 2.6 (icon PNGs).

**Spec:** `docs/superpowers/specs/2026-12-24-web-foundation-design.md` (and Part I §20 of `docs/superpowers/specs/2026-12-24-dune-design.md`). Visual source of truth: `docs/design/reference/main-screen-v9.html`. PWA source: the whup zip, unpacked at `$SCRATCH/whup/whup/frontend` (`unzip ~/whup.zip`).

## Global Constraints

- English only in code, names, comments, docs, commits, file names.
- `"license": "AGPL-3.0-only"` in `web/package.json`.
- Conventional Commits, scope `web` (`feat(web): …`, `chore(web): …`). Commit by path (another session may have uncommitted changes in `crates/`).
- Run `scripts/verify.sh` before every commit.
- Every `.ts`/`.svelte` file ≤ 300 lines; cognitive complexity ≤ 15 (Biome).
- Blank line before `return`, before and after `if` blocks, after multi-line declarations (ESLint `@stylistic/padding-line-between-statements`).
- No `any`, no `as` type assertions except `as const`; no non-null `!`.
- TDD: write the failing test first.
- Colors only through tokens (`var(--…)`); no hex in components (hex allowed in `tokens.css`, the identicon palette constant, and generated icon files).
- Square corners everywhere; Scientifica font; purple focus; 2px left-border accents; pixelarticons only.
- Do not edit `web/src/lib/proto/` (generated).

## Review Focus

1. An agent picture URL that fails to load: `Avatar` falls back to the identicon, never a broken image. (Task 6.)
2. The same name always draws the same identicon; different names (Pearl, Tony) draw different ones. (Task 6.)
3. The service worker never caches or intercepts `/v1/*` (HTTP API and WebSocket): `shouldBypassCache` returns true for them. (Task 3.)
4. Long names and activities (40+ chars) in `SidebarItem`, `Mention` and `ServerIcon` labels truncate with an ellipsis instead of breaking layout. (Tasks 7, 8.)
5. `StatBar` with values outside 0–100 or `NaN` clamps to 0–100 and shows the clamped number. (Task 8.)

---

### Task 1: SvelteKit scaffold and quality gate

**Files:**
- Modify: `web/package.json`, `web/tsconfig.json`, `scripts/verify.sh`, `.gitignore`
- Create: `web/svelte.config.js`, `web/vite.config.ts`, `web/biome.json`, `web/eslint.config.js`, `web/knip.json`, `web/src/app.html`, `web/src/app.d.ts`, `web/src/routes/+layout.ts`, `web/src/routes/+layout.svelte`, `web/src/routes/+page.svelte`, `web/vitest-setup.ts`
- Test: `web/src/routes/page.test.ts`

**Interfaces:**
- Produces scripts in `web/package.json`: `dev`, `build`, `check` (svelte-kit sync + svelte-check), `test` (vitest run), `lint` (biome lint + eslint), `format:check` (biome format), `dead` (knip), `verify` (all of these then build).
- `$lib` alias as SvelteKit default. `+layout.ts`: `export const ssr = false; export const prerender = false;` (SPA).

- [ ] **Step 1:** Add dependencies with `bun add -d` (versions in Tech Stack). `package.json`: `"license": "AGPL-3.0-only"`, `"type": "module"`. `svelte.config.js`: `adapter-static` with `fallback: 'index.html'`, `compilerOptions.runes: true`. `vite.config.ts`: `sveltekit()`, Vitest `test: { environment: 'jsdom', setupFiles: ['./vitest-setup.ts'], include: ['src/**/*.test.ts'] }`, `resolve.conditions: ['browser']` under test. Basic SSL only when `DUNE_HTTPS=1` (`@vitejs/plugin-basic-ssl`). `tsconfig.json` extends `./.svelte-kit/tsconfig.json`, strict.
- [ ] **Step 2:** Lint config: copy whup `biome.json` rules (2 spaces, width 100, single quotes, semicolons, trailing commas, `noExcessiveCognitiveComplexity` 15, `noExplicitAny` error, `noNonNullAssertion` error), files `src/**`, `scripts/**`, `*.ts`, `*.js`, excluding `src/lib/proto/**`, `.svelte-kit`, `build`. `eslint.config.js`: the whup padding rule on `src/**/*.ts`, `scripts/**/*.ts` and `src/**/*.svelte` (svelte-eslint-parser with `typescript-eslint` parser), ignore `src/lib/proto/**`. `knip.json`: entry `src/routes/**/*.{ts,svelte}`, `src/service-worker.ts`, `scripts/*.ts`; ignore `src/lib/proto/**`.
- [ ] **Step 3: Failing test** `src/routes/page.test.ts`: render `+page.svelte`, `expect(screen.getByRole('heading', { name: 'dune' })).toBeInTheDocument()`.
- [ ] **Step 4:** Run `cd web && bun run test` → FAIL (no heading). Write `+page.svelte` with `<h1>dune</h1>` and a link to `/kit`. Run → PASS.
- [ ] **Step 5:** `verify.sh`: replace the web block with `(cd web && bun install --frozen-lockfile && bun run verify)`; keep the proto typecheck inside `check`. `.gitignore`: `web/.svelte-kit/`, `web/build/`.
- [ ] **Step 6:** Run `scripts/verify.sh` → PASS. Commit `chore(web): scaffold sveltekit with the quality gate`.

### Task 2: Tokens, base CSS and the Scientifica font

**Files:**
- Create: `web/src/lib/styles/tokens.css`, `web/src/lib/styles/base.css`, `web/static/fonts/scientifica-{regular,bold,italic}.woff2`, `web/static/fonts/LICENSE-scientifica.txt`
- Modify: `web/src/routes/+layout.svelte`, `web/src/app.html`
- Test: `web/src/lib/styles/tokens.test.ts`

**Interfaces:**
- Produces CSS custom properties (exact names, used by every later task): `--bg-rail #141414`, `--bg-dim #1b1b1b`, `--bg0 #282828`, `--bg1 #32302f`, `--bg3 #45403d`, `--bg-purple #443840`, `--border-mention #5a4a54`, `--fg #ddc7a1`, `--fg-bright #fbf1c7`, `--red #ea6962`, `--orange #e78a4e`, `--yellow #d8a657`, `--green #a9b665`, `--aqua #89b482`, `--blue #7daea3`, `--purple #d3869b`, `--grey #928374`, `--grey-dim #7c6f64`; `--font-mono: 'Scientifica', monospace`; `--text-base 14px`, `--text-sm 13px`, `--text-xs 12px`, `--text-2xs 11px`, `--leading 1.45`; `--accent-w 2px`; `--rail-w 64px`, `--side-w 260px`, `--right-w 290px`, `--bar-h 34px`, `--head-h 38px`; `--space-1 2px` … `--space-6 14px` (2, 4, 6, 8, 10, 12, 14 → `--space-1`…`--space-7`).

- [ ] **Step 1: Failing test** `tokens.test.ts`: read `tokens.css` with `node:fs`, assert it declares each palette token above with its exact hex (table-driven over the list).
- [ ] **Step 2:** Run → FAIL. Write `tokens.css`. Run → PASS.
- [ ] **Step 3:** Fonts: convert `~/projs/pixelart-nerdfont/out/ScientificaNerdFont-{Regular,Bold,Italic}.ttf` to WOFF2 once with `bunx --bun wawoff2 compress <in> <out>` (or any equivalent); commit the outputs and the font's OFL license text. `base.css`: `@font-face` for the three faces (`font-family: 'Scientifica'`, `font-display: block`), reset (`box-sizing`, margins), `*, *::before, *::after { border-radius: 0 !important; }`, `html, body` background `--bg-dim`, color `--fg`, `font: var(--text-base)/var(--leading) var(--font-mono)`, `-webkit-font-smoothing: none`, `font-synthesis: none`, `:focus-visible { outline: 2px solid var(--purple); outline-offset: -2px; }`, scrollbar colors (`--bg3` on `--bg-dim`). Preload the regular face in `app.html`.
- [ ] **Step 4:** Import both in `+layout.svelte`. Run `scripts/verify.sh` → PASS. Commit `feat(web): add v9 tokens, base styles and the scientifica font`.

### Task 3: PWA layer from whup

**Files:**
- Create: `web/src/lib/pwa/{PwaRoot.svelte,index.ts,capabilities.ts,install.svelte.ts,keyboard.svelte.ts,offline-html.ts,selection-guard.ts,sw-policy.ts,theme-color.ts,wco.svelte.ts,zoom-guard.ts}`, `web/src/lib/styles/{pwa-base.css,touch-targets.css}`, `web/src/service-worker.ts`, `web/static/manifest.webmanifest`
- Create: `web/src/lib/navigation/{drag.ts,index.ts,motion.ts,physics.ts,platform.ts,predictive-back.ts,stack-history.ts,swipe-back.ts,ViewLevel.svelte,ViewStack.svelte}`
- Modify: `web/src/app.html`, `web/src/routes/+layout.svelte`
- Test: `web/src/lib/pwa/pwa.test.ts`, `web/src/lib/navigation/navigation.test.ts`

**Interfaces:**
- Produces: `PwaRoot` (wraps the app in `+layout.svelte`; no theme prop), `shouldBypassCache(url: URL, request: { method: string; mode?: string }): boolean`, the whup `navigation` exports unchanged (`axisTransition`, `springs`, `ViewStack`, `swipeBack`, …).

- [ ] **Step 1: Failing tests:** port whup `tests/pwa.test.ts` and `tests/navigation.test.ts` to Vitest (`bun:test` → `vitest`), next to the modules. Add `shouldBypassCache` cases: `/v1/auth/login` POST → true, `/v1/ws` GET → true, `/_app/immutable/x.js` GET → false, `/kit` navigate → false.
- [ ] **Step 2:** Run → FAIL (modules missing).
- [ ] **Step 3:** Copy the whup modules. Changes: replace `theme.svelte.ts` with `theme-color.ts` exporting `syncThemeColor(color = '#1b1b1b')` (dark only, no storage, no system watch); drop `acquireOverlayScrim` unless a ported file uses it; `--m3c-surface` → `--bg-dim`, `--m3c-on-surface` → `--fg`, `--m3c-primary` → `--purple`, other `--m3c-*` → nearest v9 token; storage keys `whup:*` → `dune:*`; Portuguese strings → English; remove Tailwind `@utility` blocks from `pwa-base.css` (plain classes instead). `sw-policy.ts` bypasses any path starting with `/v1/`, non-GET requests, and cross-origin URLs. Service worker: cache names `dune-static-${version}`, precache `build`, `files`, `prerendered` from `$service-worker` (SvelteKit 3: `$app/manifest` as in whup), navigation fallback to cached `/index.html`, offline HTML page from `offline-html.ts`; drop push handling (no push yet).
- [ ] **Step 4:** `manifest.webmanifest`: `id "/"`, `name "dune"`, `short_name "dune"`, `description "Personal AI harness"`, `start_url "/"`, `display "standalone"`, `display_override ["window-controls-overlay", "standalone"]`, `background_color` and `theme_color "#1b1b1b"`, icons `/icons/icon-192.png`, `/icons/icon-512.png`, `/icons/icon-maskable-512.png` (maskable), `/brand/dune.svg` (any). `app.html`: whup's viewport meta, Apple meta tags (`apple-mobile-web-app-title` dune, status bar `black-translucent`), `theme-color #1b1b1b`, manifest link, apple-touch-icon `/icons/apple-touch-icon.png`, English splash fallback without the theme script.
- [ ] **Step 5:** Run tests → PASS. Run `scripts/verify.sh` → PASS (knip may flag unused navigation exports: they are consumed later; list `src/lib/navigation/index.ts` as a knip entry). Commit `feat(web): port the pwa layer and gesture engine from whup`.

### Task 4: App icons, Icon component and the kit page

**Files:**
- Create: `web/static/brand/dune.svg` (copy of `~/pictures/icons/dune.svg`), `web/src/lib/icons/dune-mono.svg` source, `web/scripts/build-app-icons.ts`, `web/static/icons/{icon-192.png,icon-512.png,icon-maskable-512.png,apple-touch-icon.png}`, `web/static/favicon.svg` (copy of the color icon)
- Create: `web/scripts/build-icon-set.ts`, `web/src/lib/icons/names.json`, `web/src/lib/icons/paths.ts` (generated), `web/src/lib/components/Icon.svelte`, `web/src/lib/components/Logo.svelte`, `web/src/lib/components/index.ts`
- Create: `web/src/routes/kit/+page.svelte`, `web/src/lib/kit/{KitSection.svelte,sample.ts}`
- Test: `web/src/lib/components/Icon.test.ts`, `web/src/lib/components/Logo.test.ts`, `web/scripts/build-app-icons.test.ts`

**Interfaces:**
- `build-app-icons.ts`: `export function iconPlan(): { file: string; size: number; padding: number }[]` and a main that renders `static/brand/dune.svg` with resvg on a `#1b1b1b` square: 192 (pad 0), 512 (pad 0), apple-touch 180 (pad 18), maskable 512 (glyph scaled ×16 = 384 centered, pad 64). Script `icons:app`.
- `build-icon-set.ts`: reads `names.json` (array of pixelarticons names plus `"dune"`), writes `paths.ts`: `export const iconPaths = { name: '<inner svg markup>' , … } as const; export type IconName = keyof typeof iconPaths;`. Source SVGs from `node_modules/pixelarticons/svg/<name>.svg`; `dune` from `src/lib/icons/dune-mono.svg`. Script `icons:set`. Names: match each v9 inline icon path against the pixelarticons SVGs (home, mood/robot for quick agents, plus, inbox, article/note, alert/upload, git-merge, hash/grid, device-phone, test tube/flask, paint, file, book, sliders, server, users, chart, zap, cpu, hard-drive, …); record the final list in `names.json`.
- `Icon.svelte`: props `{ name: IconName; size?: 12 | 14 | 16 | 24; label?: string }`; `<svg viewBox="0 0 24 24" fill="currentColor" shape-rendering="crispEdges" width={size} height={size}>`; `aria-hidden="true"` unless `label` is set (then `role="img"`, `aria-label`).
- `Logo.svelte`: props `{ variant?: 'color' | 'mono'; size?: 24 | 48 | 72 | 96 }` (default `color`, 48); color renders `<img src="/brand/dune.svg" alt="dune" style="image-rendering: pixelated">`; mono renders `<Icon name="dune" label="dune">`.
- `KitSection.svelte`: props `{ title: string; children: Snippet }`, renders a v9 `.sec` header and a `--bg0` panel. `sample.ts`: v9 agents (`Agent[]` from proto: Pearl orchestrator waiting_owner, Tony reverse engineer working on devbox, Mark developer working on build-box, Leo developer working "fuzz adb bridge 3/12" on build-box, CEO, CTO, Saul, John idle) and machines (`Machine[]`: build-box 72/32/28, devbox 18/47/61, mac idle, prod ssh idle).

- [ ] **Step 1: Failing tests:** `iconPlan()` returns the four entries above; `Icon` renders an svg with `aria-hidden="true"` and no accessible name by default, `role="img"` with `aria-label` when `label` is given, width/height equal `size`; `Logo` color renders an `img` named `dune` with `src` `/brand/dune.svg`, mono renders an svg named `dune`.
- [ ] **Step 2:** Run → FAIL. Implement. Run `bun run icons:app && bun run icons:set`; commit the outputs. Run tests → PASS.
- [ ] **Step 3:** `/kit` page: title row with `<Logo>` and "dune · kit", then a `KitSection` for Icon (grid of every `IconName` with its name at 16 and 24) and Logo (both variants, all sizes). Add a `/kit` test: renders heading `kit` and a section titled `Icon`.
- [ ] **Step 4:** Run `scripts/verify.sh` → PASS. Commit `feat(web): add app icons, the icon set and the kit page`.

### Task 5: Badge, Button and Card

**Files:**
- Create: `web/src/lib/components/{Badge,Button,Card}.svelte` and `*.test.ts`
- Modify: `web/src/lib/components/index.ts`, `web/src/routes/kit/+page.svelte`

**Interfaces:**
- `Badge`: `{ tone?: 'default' | 'warn' | 'red'; children: Snippet }`; v9 `.badge` (bg `--bg0`, padding 0 6px, `--text-xs`; warn: color `--yellow`; red: bg `--red`, color `--bg-dim`).
- `Button`: `{ variant?: 'default' | 'primary' | 'danger'; href?: string; children: Snippet } & HTMLButtonAttributes`; renders `<a>` when `href`, else `<button type="button">` (type overridable). v9 `.btn` colors and hovers; `:active` translates 1px down (press feedback), no transition under `prefers-reduced-motion`.
- `Card`: `{ accent?: 'none' | 'warn' | 'red' | 'blue'; onclick?: () => void; class?: string; children: Snippet }`; v9 `.card` (bg `--bg0`, padding 8px 10px, 2px left border `--bg3` or accent color). With `onclick`: rendered as `<button>` with `.ib` hover (`--bg1`), full width, left aligned.

- [ ] **Step 1: Failing tests:** Badge renders children and `data-tone`; Button default is `type="button"`, `href` renders a link with that href, `onclick` fires, `disabled` blocks clicks; Card without onclick is not a button, with onclick is a button and fires, `data-accent` matches.
- [ ] **Step 2:** Run → FAIL. Implement. Run → PASS.
- [ ] **Step 3:** Kit sections for each, all variants (Card examples: the three v9 inbox cards).
- [ ] **Step 4:** `scripts/verify.sh` → PASS. Commit `feat(web): add badge, button and card`.

### Task 6: StatusSquare and Avatar with the identicon

**Files:**
- Create: `web/src/lib/components/{StatusSquare,Avatar}.svelte`, `web/src/lib/components/identicon.ts` and tests
- Modify: `index.ts`, kit page

**Interfaces:**
- `identicon.ts`: `export const IDENTICON_PALETTE = ['#ea6962','#d8a657','#a9b665','#7daea3','#d3869b','#e78a4e','#89b482','#ddc7a1'] as const`; `export function fnv1a(text: string): number` (v9 `h`); `export function identicon(name: string): { color: string; cells: boolean[][] }` (8×8, border rows/cols false, mirrored left/right, the v9 algorithm: `x = Math.imul(x ^ (x >>> 13), 1274126177) >>> 0`, cell on when `x % 100 < 52`, iterate `y` 1..6 then `x` 1..3).
- `StatusSquare`: `{ status: AgentStatus | 'offline'; size?: 8 | 10 }`; colors: working `--yellow`, idle `--green`, waiting_owner `--green`, error `--red`, offline `--grey-dim`. `role="img"` with `aria-label` = status in words (`working`, `idle`, `waiting on you`, `error`, `offline`).
- `Avatar`: `{ name: string; src?: string | null; size?: 14 | 22 | 28 | 36 | 44; status?: AgentStatus | 'offline' }`; shows `<img alt={name}>` when `src` is set and has not errored, else a `<canvas>` 8×8 painted from `identicon(name)` on `--bg1` (`#32302f`), CSS `image-rendering: pixelated`, `role="img"` `aria-label={name}`. With `status`, a `StatusSquare` sits at the bottom-right corner with a 2px `--bg-dim` border (v9 `.mav .sq`).

- [ ] **Step 1: Failing tests:** `fnv1a('Pearl')` equals the v9 value (compute once from the v9 function and pin it); `identicon('Pearl')` is deterministic, mirrored (`cells[y][x] === cells[y][7 - x]`), borders false, color in palette; `identicon('Pearl')` ≠ `identicon('Tony')`; StatusSquare label per status; Avatar with `src` renders an img, after firing `error` on it renders the identicon role img named the agent; Avatar with `status` contains the status square.
- [ ] **Step 2:** Run → FAIL. Implement. Run → PASS.
- [ ] **Step 3:** Kit: all statuses; avatars for every sample agent at every size, with and without status, one with a broken `src`.
- [ ] **Step 4:** `scripts/verify.sh` → PASS. Commit `feat(web): add status square and avatar with identicon`.

### Task 7: Mention, SectionHeader, SidebarItem and ServerIcon

**Files:**
- Create: `web/src/lib/components/{Mention,SectionHeader,SidebarItem,ServerIcon}.svelte` and tests
- Modify: `index.ts`, kit page

**Interfaces:**
- `Mention`: `{ agent: string; src?: string | null; onclick?: () => void }`; v9 `.mention`: inline-flex chip, bg `--bg-purple`, 1px `--border-mention` border, `--fg-bright`, 14px avatar + name, no `@`; hover bg `--purple`, color `--bg-dim`; button when `onclick`; name truncates (`max-width: 16ch`, ellipsis) with `title={agent}`.
- `SectionHeader`: `{ children: Snippet; trailing?: Snippet }`; v9 `.sec` (`--grey`, `--text-xs`, uppercase as written, letter-spacing .05em, padding 8px 12px 4px).
- `SidebarItem`: `{ icon?: IconName; active?: boolean; sub?: boolean; dim?: boolean; href?: string; onclick?: () => void; badge?: Snippet; children: Snippet }`; v9 `.item` (`.on` = active, `.sub` = 26px left padding and `└ ` prefix, `.c-dim`); `<a>` with `href`, else `<button>`; `aria-current="page"` when active; label truncates with ellipsis, badge pinned right.
- `ServerIcon`: `{ label: string; variant?: 'project' | 'home' | 'agents' | 'add'; active?: boolean; pending?: number; working?: boolean; src?: string | null; onclick?: () => void }`; v9 `.srv` 44×44 square button with `aria-label={label}`; project without `src` shows the identicon of `label` at 44; home/agents/add show their icon at 24; `.on` outline + left white bar; red pip with `pending` (hidden at 0, `99+` above 99); yellow dot when `working`; add variant dashed border, green.

- [ ] **Step 1: Failing tests:** Mention shows the name and no `@`, is a button only with onclick, has `title`; SidebarItem active sets `aria-current="page"`, `href` renders a link, sub shows `└`, badge renders; ServerIcon accessible name is `label`, pip shows `3` for 3, nothing for 0, `99+` for 150, working dot present when `working`.
- [ ] **Step 2:** Run → FAIL. Implement. Run → PASS.
- [ ] **Step 3:** Kit: a mini rail (home, club-device active pending 1, dune working, infra pending 1, agents, add), the v9 sidebar items (Inbox with red badge 3, agents active, threads as sub, `14 closed` dim, views, docs with `approve` warn badge), mentions in a sentence, one 40-char name.
- [ ] **Step 4:** `scripts/verify.sh` → PASS. Commit `feat(web): add mention, section header, sidebar item and server icon`.

### Task 8: ToolLine and StatBar

**Files:**
- Create: `web/src/lib/components/{ToolLine,StatBar}.svelte` and tests
- Modify: `index.ts`, kit page

**Interfaces:**
- `ToolLine`: `{ name: string; summary: string; status: ToolStatus }`; v9 `.tool` (bg `--bg-dim`, 2px left border: done `--green`, running `--yellow`, failed `--red`; `--grey`, `--text-sm`); text `name  summary`; running shows a status label `running` for screen readers (`aria-label` on the line: `<name>: <status>`); long summaries wrap.
- `StatBar`: `{ value: number; tone: 'cpu' | 'mem' | 'disk'; label?: string; compact?: boolean }`; tone → color and icon (cpu `--blue` + cpu icon, mem `--purple` + memory icon, disk `--green` + hard-drive icon; exact icon names from Task 4). Compact: icon + `NN%` (v9 `.stat`). Full: label, 4px track `--bg0` with fill, percent (v9 `.res`). `role="meter"`, `aria-valuemin=0`, `aria-valuemax=100`, `aria-valuenow` clamped. `export function clampPct(n: number): number` in a module script (NaN → 0, round to integer, clamp 0..100).

- [ ] **Step 1: Failing tests:** ToolLine `data-status` and accessible label per status; `clampPct(-5) === 0`, `clampPct(140) === 100`, `clampPct(NaN) === 0`, `clampPct(71.6) === 72`; StatBar meter `aria-valuenow` and visible text use the clamped value; tone sets `data-tone`.
- [ ] **Step 2:** Run → FAIL. Implement. Run → PASS.
- [ ] **Step 3:** Kit: the v9 tool lines (`codegraph.rename … (exact, 31 refs)` done, `run_task build · on build-box · queued 1/2` running, one failed); stats for build-box and devbox, compact and full, plus 0, 100 and an out-of-range value.
- [ ] **Step 4:** `scripts/verify.sh` → PASS. Commit `feat(web): add tool line and stat bar`.
