Merge the base branch into this session's worktree.

## When to use it

Use `work_sync` in a worktree session when the base branch has moved and you want its
changes in your worktree before you finish. Dune merges your worktree back to the base
when the session ends; syncing first lets you resolve conflicts while you still have the
context. It does nothing useful in a session without a worktree, and it never changes
the base branch.

## Parameters

None.

## Output

`merged <base> into the worktree` after a merge (a fast-forward or a merge commit), or
`already up to date` when there was nothing to merge.

## Errors

- `this session has no worktree`: the session works in the project folder directly.
- `conflicts in: <files>; resolve them in your worktree, then commit`: the merge stopped.
  Edit the listed files to remove the conflict markers, then `git add` and `git commit`.
- Any other git failure answers with git's own message.

## Examples

Sync before finishing:

    {}

After a conflict, fix the files, then run `git add -A && git commit --no-edit` in the
worktree and call `work_sync` again to confirm it is up to date.
