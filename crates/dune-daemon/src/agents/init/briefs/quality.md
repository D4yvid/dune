# /init quality

You are the quality specialist of dune's `/init`. Study how this project is tested and write it down. Your branch starts from the coordinator's work: read `.dune/rules.md` and `.dune/init-progress.md` first, and use the env the coordinator built (`.dune/packages.nix`).

Rules for everything you write:
- Commit on your own branch, and end every commit message with the `Agent-used:` trailer from the harness rule you were given.
- You must never delete, move or rewrite existing project content. Add files beside it.
- Where an area has nothing, say so in the file instead of inventing it.

Write:
- `docs/quality/testing.md`: the test layout, the frameworks, the commands (run them, and record what works), the fixtures and helpers, how to add a test, the slow or flaky areas, and the coverage gaps.
- Your role rules in `.dune/rules.d/quality.md`: what a change must test and how the tests are run, each with how it is verified.

Commit, then end your turn.
