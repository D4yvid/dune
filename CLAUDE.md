# Rules for agents

1. Write everything in English: code, names, comments, docs, commit messages, file and folder names.
2. The license is AGPL-3.0-only. Set `license = "AGPL-3.0-only"` in every crate.
3. Use Conventional Commits for every commit: `feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`, `ci:`, `perf:`, `build:`, with an optional scope (several separated by commas, as in `fix(store,daemon):`). `scripts/check-commits.sh` enforces this.
4. Use GitFlow. Work on a `feature/*` or `bugfix/*` branch, branched from `master`. Merge into `master` only by pull request, and only with the owner's permission. Never commit to `main` or `master`.
5. Keep each source file at 300 lines or fewer. Keep the cognitive complexity of each function at 15 or lower.
6. Do not use `unwrap()` or `expect()` outside tests. Do not use `as` casts; use `From` or `TryFrom`. Do not use `unsafe`.
7. Put a blank line before `return`, before and after `if` blocks, and after multi-line `let` statements.
8. Write a failing test before you write the behavior (TDD).
9. Send JSON in WebSocket text frames for messages. Send binary frames for streams: `0x02`, stream `u32` big-endian, seq `u32` big-endian, then the payload.
10. Version the wire additively: ignore unknown fields, decode unknown event types to `Event::Unknown`, answer unknown commands with `unknown_command`. Keep the envelope version at `v = 1`. Set `PROTOCOL_MIN = 1` and `PROTOCOL_MAX = 1`.
11. Generate the TypeScript types from `dune-proto` into `web/src/lib/proto/` and commit them. CI fails if they are out of date.
12. Build for one owner only: one owner account, no tenant columns.
13. Support Linux x86-64 and aarch64.
14. Run `scripts/verify.sh` before every commit.
