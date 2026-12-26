Build this session's project package environment through dune.

## When to use it

Use `env_build` after you edit the project's package set (its Nix environment file) so
that the tools it names exist. Dune builds the environment for you, in this session's
worktree when it has one and otherwise in the project, and tells you where to find the
binaries. It needs the dune daemon: without a connection to it the tool answers with an
error. Do not use it to install packages by hand.

## Parameters

None.

## Output

A line that names the build result and how to put its `bin` folder on `PATH` for your
commands. New sessions get it on `PATH` automatically.

## Errors

- `this session has no usable connection to the daemon (see the server log)`: the bridge to
  dune is missing or was refused.
- `bridge: timed out waiting for the daemon`: a call waits at most 30 minutes.
- The daemon's own message when the build fails, for example a Nix evaluation error: fix
  the environment file and call `env_build` again.
- A session without a project gets an error from the daemon.

## Examples

Build after editing the package set:

    {}

Then run a command with the new tools:

    PATH=<path>/bin:$PATH <command>
