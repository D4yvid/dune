import type { IconName } from '../icons/paths.ts';

/** A slice of nixpkgs for the local catalog: [attribute, version, description]. */
type Row = [string, string, string];

export const libraryPackages: Row[] = [
  ['python3Packages.requests', '2.32.3', 'HTTP library for Python'],
  ['python3Packages.numpy', '2.1.3', 'Arrays and numerical computing'],
  ['python3Packages.pandas', '2.2.3', 'Data frames and analysis'],
  ['python3Packages.pytest', '8.3.4', 'Testing framework'],
  ['python3Packages.fastapi', '0.115.6', 'Web APIs with type hints'],
  ['python3Packages.pydantic', '2.10.3', 'Data validation with type hints'],
  ['python3Packages.httpx', '0.28.1', 'HTTP client, sync and async'],
  ['python3Packages.pillow', '11.0.0', 'Image processing'],
  ['python3Packages.matplotlib', '3.9.3', 'Plotting'],
  ['python3Packages.sqlalchemy', '2.0.36', 'SQL toolkit and ORM'],
  ['nodePackages.pnpm', '9.15.0', 'Fast, disk-efficient package manager'],
  ['nodePackages.prettier', '3.4.2', 'Code formatter'],
  ['nodePackages.eslint', '9.17.0', 'JavaScript linter'],
  ['nodePackages.typescript', '5.7.2', 'TypeScript compiler'],
  ['nodePackages.vercel', '39.2.2', 'Vercel CLI'],
  ['rubyPackages.rails', '8.0.1', 'Web framework'],
  ['rubyPackages.rspec', '3.13.0', 'Testing framework'],
  ['rubyPackages.nokogiri', '1.17.2', 'HTML and XML parser'],
  ['perlPackages.DBI', '1.645', 'Database interface'],
  ['perlPackages.Moose', '2.2207', 'Object system'],
  ['haskellPackages.aeson', '2.2.3.0', 'JSON parsing and encoding'],
  ['haskellPackages.lens', '5.3.2', 'Lenses, folds and traversals'],
  ['haskellPackages.pandoc', '3.6', 'Document converter library'],
  ['rPackages.ggplot2', '3.5.1', 'Grammar of graphics plotting'],
  ['rPackages.dplyr', '1.1.4', 'Data manipulation'],
  ['luaPackages.luasocket', '3.1.0', 'Network support for Lua'],
  ['luaPackages.busted', '2.2.0', 'Testing framework'],
  ['ocamlPackages.dune_3', '3.17.0', 'OCaml build system'],
  ['ocamlPackages.lwt', '5.9.0', 'Cooperative threads'],
];

export const otherPackages: Row[] = [
  ['eza', '0.20.13', 'Modern ls'],
  ['htop', '3.3.0', 'Process viewer'],
  ['wget', '1.25.0', 'Download files over HTTP'],
  ['openssl', '3.3.2', 'TLS and crypto toolkit'],
  ['postgresql_17', '17.2', 'PostgreSQL server and client'],
  ['redis', '7.2.6', 'In-memory data store'],
  ['ffmpeg', '7.1', 'Audio and video converter'],
  ['imagemagick', '7.1.1-43', 'Image manipulation'],
  ['pandoc', '3.6', 'Document converter'],
  ['graphviz', '12.2.1', 'Graph drawing'],
  ['nmap', '7.95', 'Network scanner'],
];

/** Everyday development tools: [attribute, name, version, description, pixel icon]. Logos for those with one. */
export const devTools: [string, string, string, string, IconName][] = [
  ['git', 'Git', '2.47.1', 'Version control: commits, branches, history and merges', 'git-branch'],
  ['ripgrep', 'ripgrep', '14.1.1', 'Searches a whole tree for a pattern, fast (rg)', 'search'],
  ['fd', 'fd', '10.2.0', 'Finds files by name, a simpler and faster find', 'search'],
  ['jq', 'jq', '1.7.1', 'Slices, filters and reshapes JSON on the command line', 'code'],
  ['yq-go', 'yq', '4.44.6', 'jq for YAML, JSON and XML', 'code'],
  ['fzf', 'fzf', '0.57.0', 'Fuzzy finder for files, history and any list', 'filter'],
  ['bat', 'bat', '0.24.0', 'cat with syntax highlighting and git changes', 'file-text'],
  [
    'tmux',
    'tmux',
    '3.5a',
    'Terminal multiplexer: sessions that survive a dropped connection',
    'terminal',
  ],
  ['curl', 'curl', '8.11.1', 'Talks to URLs: HTTP requests, downloads and uploads', 'download'],
  ['sqlite', 'SQLite', '3.47.2', 'The embedded SQL database and its shell', 'database'],
  ['just', 'just', '1.38.0', "Runs the project's commands from a justfile", 'terminal'],
  ['shellcheck', 'ShellCheck', '0.10.0', 'Finds bugs in shell scripts', 'check'],
  ['hyperfine', 'hyperfine', '1.19.0', 'Benchmarks commands with statistics', 'clock'],
  ['watchexec', 'watchexec', '2.2.1', 'Runs a command again when files change', 'reload'],
  [
    'android-tools',
    'Android platform tools',
    '35.0.2',
    'adb and fastboot, to drive Android devices',
    'smartphone',
  ],
  ['protobuf', 'Protocol Buffers', '29.1', 'protoc, the protobuf compiler', 'box'],
];

/** Tools that have a logo, drawn by scripts/build-brand-logos.ts. */
export const TOOL_LOGOS = new Set([
  'git',
  'tmux',
  'sqlite',
  'android-tools',
  'postgresql_17',
  'redis',
]);
