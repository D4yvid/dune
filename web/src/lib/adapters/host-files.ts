/** A file or folder on the devbox, for the file picker. */
export type HostEntry = { name: string; path: string; dir: boolean };

export type HostFilesAdapter = {
  /** The owner's home, where the picker starts. */
  home(): string;
  /** A folder's entries, folders first; empty for a path that is not a folder. */
  list(path: string): HostEntry[];
};

/** The devbox's files as nested names; a folder ends in `/`. */
const TREE: Record<string, string[]> = {
  '/': ['home/', 'work/', 'etc/'],
  '/home': ['owner/'],
  '/home/owner': ['projs/', '.ssh/', '.config/', 'notes.md'],
  '/home/owner/projs': ['club-device/', 'dune/', 'moe/', 'site/'],
  '/home/owner/projs/club-device': ['app/', 'adb/', 'docs/', 'flake.nix', 'README.md'],
  '/home/owner/projs/dune': ['crates/', 'web/', 'docs/', 'Cargo.toml', 'flake.nix'],
  '/home/owner/projs/moe': ['src/', 'README.md'],
  '/home/owner/projs/site': ['src/', 'package.json'],
  '/home/owner/.ssh': [
    'id_ed25519',
    'id_ed25519.pub',
    'id_rsa',
    'id_rsa.pub',
    'known_hosts',
    'config',
  ],
  '/home/owner/.config': ['dune/', 'nix/'],
  '/work': ['club-device/', 'scratch/'],
  '/work/club-device': ['app/', 'adb/', 'flake.nix'],
  '/etc': ['hosts', 'nix/'],
};

const join = (dir: string, name: string) => (dir === '/' ? `/${name}` : `${dir}/${name}`);

/** The devbox's files, local until the daemon serves `host.files`. */
export function localHostFiles(): HostFilesAdapter {
  return {
    home: () => '/home/owner',
    list(path) {
      const names = TREE[path] ?? [];

      return names
        .map((n) => ({
          name: n.replace(/\/$/, ''),
          path: join(path, n.replace(/\/$/, '')),
          dir: n.endsWith('/'),
        }))
        .toSorted((a, b) => Number(b.dir) - Number(a.dir) || a.name.localeCompare(b.name));
    },
  };
}
