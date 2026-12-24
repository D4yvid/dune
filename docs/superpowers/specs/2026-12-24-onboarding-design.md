# Onboarding (frontend): design

Status: approved by the owner in conversation, 2026-12-24.
System design: `docs/DESIGN.md` §25.2 (Onboarding). This document covers the frontend screens for its steps 2 and 3; the claim step and engine logins come later.

## Intent

The first time the owner signs in, dune shows a linear onboarding before the main screen. The owner picks the agents, the tools and the languages they use, so dune can prepare the environment where agents run (installed into the agent user's Nix profile, §25.2). The main (Discord-style) layout comes after this.

## Goals

- A linear flow of three steps, then a summary: **Agents**, **Tools**, **Languages**, **Done**.
- **Agents**: a grid of cards only. Each card shows the agent's official logo, its name and an "Install" button. Installing shows a progress bar on the card, then "Installed". Several installs can run at once. A failure shows on the card with "Retry".
- **Tools** and **Languages** share one layout: a grid of presets at the top, then a list of rows. Each row has a checkbox, an icon (the official logo), the name and a short description. A preset toggles all its items: turning it on selects them; turning it off clears only the items no other selected preset still needs. A preset shows on, off or mixed.
- A footer with "Back", "Skip" and "Continue" on every step, and a "Step N of 3" header. Every step is skippable (§25.2).
- Progress is saved: a reload returns to the same step with the same choices. Finishing marks onboarding done; signed-in visits then go to the main screen.

## Non-goals

- The claim step (setup code) and the engine logins (PTY, login adapters): later plans, per §25.2.
- Real installation: the frontend runs on the local adapter (simulated progress, choices saved in the browser) until the daemon implements `engine.*` and `tool.*`.
- Settings pages to change choices later.

## Decisions

- **Logos**: official SVG logos, not pixelated (owner's call). Agents come from `@lobehub/icons-static-svg` (MIT), tools and languages from `devicon` (MIT), copied into `web/static/brands/` by a script with their licenses. Brand colors are allowed in these logo files only; components still use tokens.
- **API names** follow §25.2: `engine.available|install`, `tool.available|install`; languages are tool-catalog entries with `kind: 'language'`. Install progress arrives as events; the local adapter simulates them.
- **Copy**: English UI strings (DESIGN.md §5).

## Catalog (first version)

- Agents: Claude Code, Codex, Gemini CLI, Antigravity, Kimi, Cursor, GitHub Copilot, OpenCode, Amp, Qwen Code.
- Tools: GitHub CLI, GitLab CLI, Docker, kubectl, Helm, AWS CLI, Google Cloud CLI, Cloudflare (wrangler), Terraform.
- Tool presets: Web (GitHub CLI, Docker), Kubernetes (kubectl, Helm, Docker), AWS (AWS CLI, Terraform), Google Cloud (gcloud, Terraform), Cloudflare (wrangler), Infra (Terraform, AWS CLI, gcloud).
- Languages: Rust, C/C++, Go, Zig, Python, TypeScript/JavaScript, Java, Kotlin, C#, Swift, Dart, PHP, Ruby, Elixir.
- Language presets: Web (TypeScript/JavaScript, PHP), Systems (Rust, C/C++, Zig, Go), Mobile (Swift, Kotlin, Dart), JVM (Java, Kotlin), Data (Python).

## Left to the builder

Exact descriptions, card and row spacing within v9 tokens, simulated install timing.
