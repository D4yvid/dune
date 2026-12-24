# dune web: foundation and small components

Status: approved by the owner in conversation
Date: 2026-12-24
Spec: `docs/superpowers/specs/2026-12-24-dune-design.md` Part I §20 (frontend), §21 (API)

## Intent

Start the SvelteKit PWA frontend of dune. The look is mockup v9 (`docs/design/reference/main-screen-v9.html`), fixed: no agent customization, no safe mode, no per-device layouts chosen by agents. This step builds the foundation and the small components. The owner reviews them and asks for changes. The real UI (rail, sidebar, feed, team, machines) is assembled from these components later, together with the owner, one piece at a time.

The frontend must be as good a PWA as possible. The owner's reference is `whup` (his Svelte + M3-Svelte PWA): native back gestures, spring animations, keyboard tracking, safe areas, install flow, service worker. dune takes that layer and restyles it for v9.

## Goals

1. `web/` is a SvelteKit app (Svelte 5 runes, bun, static SPA build) with the quality gate wired into `scripts/verify.sh`.
2. The v9 design tokens, the Scientifica font and the pixelarticons icon set are available to every component.
3. The PWA layer from whup is ported: `pwa/` (PwaRoot, keyboard, install, selection guard, zoom guard, theme-color, WCO), `navigation/` (motion, physics, drag, swipe-back, stack history, platform, ViewStack, ViewLevel), the service worker, the manifest, `app.html` meta tags, `pwa-base.css` and `touch-targets.css`.
4. The small components exist, each with tests and an entry in the `/kit` gallery page, using v9 scenario data.

## Non-goals

- The WebSocket client and the connection to `dune serve` (fixtures mode, plan Task 7, is not built yet).
- The assembled main screen, mobile shell, inbox, channel and other screens.
- The larger composite components (Message, ApprovalCard, MachineStats, HoverCard, Composer, team list, machines list). They are assembled with the owner later.
- i18n. The UI is English only for now (spec §5: English rule).
- Light theme. v9 is dark only.

## Anti-goals

- A component that does not look like v9 (rounded corners, other colors, other icons, other font).
- Hex colors inside components instead of tokens.
- `position: fixed` on `html`/`body`, global non-passive `touchmove` listeners, unguarded writes to `document.documentElement` (whup anti-goals).
- Files over 300 lines or functions over cognitive complexity 15.

## Constraints

- CLAUDE.md rules: English, AGPL-3.0-only (`"license": "AGPL-3.0-only"` in `web/package.json`), Conventional Commits, TDD, ≤ 300 lines per file, complexity ≤ 15, blank-line rules, `scripts/verify.sh` before every commit.
- Generated proto types in `web/src/lib/proto/` stay untouched and are used for component props where a type exists (`AgentStatus`, `ToolStatus`, `MachineUsage`).
- whup code is the owner's own and may be copied into dune.

## Approaches

1. **Plain CSS with tokens, no UI framework (chosen).** v9 is plain CSS. Tokens are CSS custom properties; each component has scoped Svelte styles. No Tailwind, no m3-svelte, no bits-ui. Smallest dependency set, exact v9 look, fast on weak devices.
2. Tailwind v4 like whup. Rejected: v9 has a small, fixed visual language; utility classes add a build dependency and make v9's CSS harder to compare against.
3. m3-svelte. Rejected: Material 3 shapes and motion conflict with v9 (square, flat). `bits-ui` (headless, unstyled) is allowed for overlays and complex interactive primitives when a component needs one, as in the reference repo.

## Design

### Tooling

- `web/package.json`: SvelteKit 2, Svelte 5, Vite, `@sveltejs/adapter-static` (SPA fallback `index.html`, so the daemon can serve it later), TypeScript, svelte-check.
- Tests: Vitest with jsdom and `@testing-library/svelte` for components; plain Vitest for logic. `bun run test`.
- Lint and format: Biome (whup's `biome.json`: 2 spaces, width 100, single quotes, semicolons, trailing commas, complexity 15, no explicit any) and ESLint `@stylistic/padding-line-between-statements` (blank line before `return`/`if`, after `if` and multi-line declarations) on `src/**/*.ts` and the `<script>` of `.svelte` files. knip for dead code. dependency-cruiser for architecture boundaries (no cycles, lib never imports routes, components never import `$app/*`, `pwa/` or `navigation/`). ESLint bans `as any`, `as never` and `as unknown as`. `web/AGENTS.md` (and `CLAUDE.md`) carries the frontend rules from the reference repo, adapted to dune.
- `scripts/verify.sh` web step: `bun install --frozen-lockfile`, lint, format check, knip, `svelte-check`, tests, `vite build`. The existing `jscpd` and file-length checks already cover `web/src` (`*.svelte`, `*.ts`).
- Dev: `bun run dev`. Self-signed HTTPS (`@vitejs/plugin-basic-ssl`) is opt-in, so the PWA can be tested from a phone on the LAN.

### Tokens and base CSS (`src/lib/styles/`)

- `tokens.css`: the v9 palette (`--bg-dim`, `--bg0`, `--bg1`, `--bg3`, `--bg-purple`, `--bg-rail #141414`, `--fg`, `--fg-bright`, `--red`, `--yellow`, `--green`, `--blue`, `--purple`, `--orange #e78a4e`, `--aqua #89b482`, `--grey`, `--grey-dim`), exactly three font sizes (owner's call): `--text` 16.5px (default), `--text-small` 14px, `--text-tiny` 11px; v9's 14px maps to default, 13px to small, 12px and 11px to tiny, line height 1.45, spacing steps used by v9, `--accent-w: 2px`, the v9 sizes (rail 64, sidebar 260, right column 290, headers 34/38).
- `base.css`: reset, `border-radius: 0` everywhere, body font and colors, purple focus ring (`:focus-visible` outline 2px `--purple`), scrollbars in palette.
- `pwa-base.css` and `touch-targets.css` from whup with `--m3c-*` replaced by dune tokens.

### Markdown

`markdown.css` styles rendered markdown under `.markdown`: headings use the default size, bold, bright, with their level as a purple prefix (`# `, `## `, `### `). The prefix appears only in markdown, never in UI headings.

### Font

Scientifica Nerd Font (Regular, Bold, Italic) from `~/projs/pixelart-nerdfont/out`, converted to WOFF2, in `static/fonts/`, with `@font-face` (`font-display: block` for the regular face, preloaded) and the license file. Pixel font: no synthetic bold, `-webkit-font-smoothing: none`, a specimen of every face at every size on `/kit`.

### Icons

pixelarticons (MIT) as the only icon set. `Icon.svelte` takes `name` and renders the inline SVG from a typed map that holds only the icons dune uses (`src/lib/icons/`), with `currentColor` and `shape-rendering: crispEdges`. A small script copies needed SVG paths from the pixelarticons package, so the bundle stays small and names are type-checked.

### PWA layer (ported from whup)

`src/lib/pwa/` and `src/lib/navigation/` keep whup's file structure, APIs and tests. Changes: tokens instead of `--m3c-*`; theme is fixed dark (theme-color `#1b1b1b`, no light/system switching); storage keys `dune:*`; strings in English. `src/service-worker.ts` precaches the app shell and assets (SvelteKit `$service-worker`), serves the SPA fallback offline, never caches `/v1/*` API or WebSocket traffic. `manifest.webmanifest`: name dune, `display: standalone`, `display_override: ["window-controls-overlay"]`, background and theme `#1b1b1b`, icons from the owner's color icon (below). `app.html`: whup's viewport and Apple meta tags, splash fallback, dark only.

### App icons

The owner's two 24×24 pixel icons, copied into the repo: `static/brand/dune.svg` (color) and `src/lib/icons/dune-mono.svg` (monochrome, `currentColor`).

- **Color**: the login screen logo (the login screen itself comes later), the favicon (SVG), and the PWA icons: PNGs rasterized with nearest-neighbor scaling at integer multiples (192, 512, Apple touch 180) on `--bg-dim`, plus a maskable 512 with the glyph inside the 80% safe zone. A script (`web/scripts/build-icons.ts`) generates the PNGs from the SVG so they never drift.
- **Monochrome**: available as `<Icon name="dune" />`, for places inside the UI where an icon takes the text color.
- `Logo.svelte`: `variant: color | mono`, `size` (integer multiples of 24 so pixels stay crisp). Shown in `/kit`.

### Small components (`src/lib/components/`)

Each has a test file, scoped CSS using tokens only, typed props, `class` passthrough where it is a container, and a section in `/kit`.

| Component | v9 source | Props (sketch) |
|---|---|---|
| `Icon` | `.pi` | `name`, `size` (16, 24, 12, 14) |
| `StatusSquare` | `.sq` | `status: AgentStatus \| 'offline'` (colors below) |
| `Avatar` | `.av`, `.mav` | `name`, `src?`, `size`, `status?` (status square in the corner). No `src`: the v9 identicon (8×8 symmetric pixels, FNV hash of the name, v9 palette) drawn on a canvas with `image-rendering: pixelated` |
| `Badge` | `.badge` | `tone: default \| warn \| red`, children |
| `Button` | `.btn` | `variant: default \| primary \| danger`, `href?`, native button attributes |
| `Card` | `.card` | `accent: none \| warn \| red \| blue`, `interactive?` (`.ib` hover) |
| `Mention` | `.mention` | `agent`, `src?`; small avatar + name chip, no `@` |
| `SectionHeader` | `.sec` | text, optional trailing slot |
| `SidebarItem` | `.item` | `icon?`, `active?`, `sub?` (thread indent), `dim?`, trailing badge slot, `href` or click |
| `ToolLine` | `.tool` | `status: ToolStatus`, `name`, `summary` (green done, yellow running, red failed) |
| `StatBar` | `.prog`, `.res`, `.stat` | `value` (0–100), `tone` (blue CPU, purple memory, green disk), optional icon and label |
| `ServerIcon` | `.srv` | rail square: `label`, `active?`, `pending?` (red count), `working?` (yellow dot), `variant: project \| home \| add` |

Status colors (v9): `working` yellow (busy), `idle`/online green, `waiting_owner` green with the owner's attention shown elsewhere, `error` red, offline grey. Builder call; the owner adjusts.

All interactive components get the press feedback and focus ring from the base CSS, and 44px hit areas on touch through `touch-targets.css`.

### `/kit` route

A gallery page in v9 style: one section per component, every variant, with v9 scenario data (Pearl, Tony, Mark, Leo, build-box, devbox…). Data lives in `src/lib/kit/sample.ts` typed with the proto types. It is the review surface for the owner.

## Left to the builder

- Exact folder names inside `src/lib/` beyond the ones named here.
- Which whup tests port unchanged and which need small edits.
- Exact token names, as long as they map 1:1 to v9 values.
