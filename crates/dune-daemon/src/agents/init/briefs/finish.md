# /init finish

The specialists are done. Their branches are merged into yours (the list below says which). Finish the run.

Rules for everything you write:
- Commit on your own branch, and end every commit message with the `Agent-used:` trailer from the harness rule you were given.
- You must never delete, move or rewrite existing project content. Add files beside it.
- Where an area has nothing, say so in the file instead of inventing it.

1. Fold the specialists' project-wide rules into `.dune/rules.md`. Keep the role-specific ones in `.dune/rules.d/`.
2. Write or merge `AGENTS.md` and `CLAUDE.md` (`CLAUDE.md` imports `AGENTS.md` with `@AGENTS.md`), at the root and in each package. They point to `.dune/rules.md`, `docs/design/`, `docs/quality/testing.md` and the rest. Merge into what exists: do not replace it.
3. Write one logbook entry, `docs/logbook/<date>-dune-init.md`, in the logbook's fixed format: Context; Timeline; Evidence; Discarded hypotheses; Decision; Lessons; Links.
4. Mark every phase done in `.dune/init-progress.md`.
5. End your answer with three lists, per area: `Found` (what the project already had), `Added` (what you and the specialists wrote) and `Could not resolve`. Put every failed or conflicting specialist under `Could not resolve`, with its note.

Commit, then end your turn. The owner merges your branch into the base.
