Find files by glob, sorted, honoring .gitignore; prefer it over shell find.

## When to use it

Use `find_files` to locate files by name or path pattern. It uses the same walker as
`search`: `.gitignore`, `.ignore` and `.git/info/exclude` apply, dot-folders are listed,
and `.git` is not. To look inside files use `search`. Do not use it to list a folder
that you want to read in full; narrow the glob.

## Parameters

- `pattern` (required): a glob matched against the path relative to the work dir, such as
  `src/**/mod.rs`. A glob without `/` also matches the file name alone, so `*.md` finds
  Markdown files at any depth.
- `path`: a folder relative to the work dir to look in. Default: the whole work dir. The
  pattern is still matched against the path from the work dir.
- `max_results`: paths to show. Default 200, at most 1000.

## Output

Relative paths, one per line, sorted by path. The answer is at most 256 KiB. When paths
are left out, the last line says `[N more files not shown; narrow the pattern or path]`,
where N counts up to 10 000 (`10000+` beyond). With no match the answer is `no files`.

## Errors

A start path inside `.git` is refused. A bad glob, or a path outside the work dir (absolute, `..` that leaves it, or a symlink
out of it), answers with a tool error.

## Examples

List every Cargo manifest:

    {"pattern": "Cargo.toml"}

List the Rust files of one folder:

    {"pattern": "crates/dune-core/**/*.rs", "max_results": 50}
