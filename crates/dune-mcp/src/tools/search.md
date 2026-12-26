Bounded, structured code search; prefer it over shell grep or rg.

## When to use it

Use `search` to find where something is defined or used. It honors `.gitignore`, `.ignore`
and `.git/info/exclude`, searches dot-folders such as `.dune` and `.github`, never enters
`.git`, and skips binary files (a file with a NUL is skipped once the NUL is seen, so matches
above it may still show). A start path inside `.git` is refused. Its answer is bounded, so it costs little context. For
file names use `find_files`; to read what you found use `read_range`. Do not use it to
count or list every match in a huge tree: narrow the pattern or the path instead.

## Parameters

- `pattern` (required): a Rust regex, or a literal string with `fixed`.
- `path`: a file or folder relative to the work dir. Default: the whole work dir.
- `glob`: only files whose relative path matches, such as `*.rs` or `src/**/*.ts`. A glob
  without `/` also matches the file name alone.
- `fixed`: treat `pattern` as a literal string. Default: false.
- `ignore_case`: match case-insensitively. Default: false.
- `context`: lines shown around each match, 0 to 5. Default: 0.
- `max_results`: matches to show. Default 100, at most 500.

## Output

One line per match, `<path>:<line>:<text>`. Context lines are `<path>-<line>-<text>`, and
`--` separates groups that are not adjacent. A line is cut to 300 characters and ends
with `…` when cut. The answer is at most 256 KiB. When matches are left out, the last
line says `[N more matches not shown; narrow the pattern or path]`, where N counts up to
10 000 (`10000+` beyond). With no match the answer is `no matches`. A file with a line over 8 MiB cannot be searched:
the answer ends with `[N files skipped: a line over 8 MiB]`.

## Errors

A bad regex, a bad glob, or a path outside the work dir (absolute, `..` that leaves it, or
a symlink out of it) answers with a tool error.

## Examples

Find definitions of a function in Rust files:

    {"pattern": "fn parse_args", "glob": "*.rs"}

Find a literal with two lines of context under `src`:

    {"pattern": "TODO(owner)", "fixed": true, "path": "src", "context": 2}
