Read numbered lines of a text file, bounded; prefer it over shell cat or head.

## When to use it

Use `read_range` to read part of a file, usually the lines that `search` pointed at. It
reads by streaming, so a huge file is as cheap as a small one, and the answer is bounded.
Do not use it for binary files, or to read a whole large file: page through it with
`start`.

## Parameters

- `path` (required): the file, relative to the work dir.
- `start`: the first line, 1-based. Default 1.
- `end`: the last line. Default: as many lines as `max_lines` allows.
- `max_lines`: lines to show at most. Default 200, at most 2000.

## Output

Lines as `<n>` and a tab and the text, with the text cut to 300 characters (`…` marks a
cut). Then a last line `[lines <a>-<b> of <total>]`. Past the end of the file it is
`[lines 0-0 of <total>]`. To continue, ask for `start` = `<b>` + 1.

## Errors

A path outside the work dir (absolute, `..` that leaves it, or a symlink out of it), a
missing file, a folder (`<path> is a folder`), a FIFO or device (`<path> is not a regular
file`), `start` of 0, or a binary file (a NUL in the first 8 KiB, answered
`<path> is a binary file`) answers with a tool error. It opens files with `openat2`, so it needs Linux 5.6 or newer
(older kernels answer `read_range needs Linux 5.6 or newer (openat2)`). A file inside `.git` can be read.

## Examples

Read the first lines of a file:

    {"path": "src/main.rs"}

Read lines 120 to 160:

    {"path": "crates/dune-core/src/lib.rs", "start": 120, "end": 160}
