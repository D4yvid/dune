import { languages, tools } from '../onboarding/catalog.ts';
import type { IconName } from '../icons/paths.ts';
import { devTools, libraryPackages, otherPackages, TOOL_LOGOS } from './nix-packages-seed.ts';

/** What a package is, for the Tools & languages pages. */
export type PackageKind = 'language' | 'tool' | 'library' | 'package';

/**
 * A nixpkgs attribute, or for a language or a tool a bundle of them (Rust is cargo, rustc and
 * rust-analyzer). Installing it puts its attributes in the project's shell.
 */
export type NixPackage = {
  id: string;
  name: string;
  description: string;
  kind: PackageKind;
  attrs: string[];
  version?: string;
  /** A library's package set: `python3Packages`, `nodePackages`. */
  set?: string;
  logo?: string;
  /** A pixel icon for one without a logo. */
  icon?: IconName;
};

export type PackageQuery = { text: string; kind?: PackageKind; set?: string };

export type NixPackagesAdapter = {
  search(query: PackageQuery): NixPackage[];
  /** The library package sets, for the Libraries filter. */
  sets(): { id: string; label: string }[];
};

/** Which attributes each onboarding language and tool stands for. */
const ATTRS: Record<string, string[]> = {
  rust: ['cargo', 'rustc', 'rust-analyzer', 'clippy', 'rustfmt'],
  'c-cpp': ['clang', 'cmake', 'clang-tools', 'gnumake'],
  go: ['go', 'gopls'],
  zig: ['zig', 'zls'],
  python: ['python3', 'uv', 'pyright'],
  typescript: ['nodejs', 'bun', 'typescript-language-server'],
  java: ['jdk', 'gradle', 'maven'],
  kotlin: ['kotlin', 'kotlin-language-server'],
  csharp: ['dotnet-sdk', 'omnisharp-roslyn'],
  swift: ['swift', 'sourcekit-lsp'],
  dart: ['dart', 'flutter'],
  php: ['php', 'phpPackages.composer', 'phpactor'],
  ruby: ['ruby', 'bundler', 'rubyPackages.ruby-lsp'],
  elixir: ['elixir', 'elixir-ls'],
  gh: ['gh'],
  glab: ['glab'],
  docker: ['docker', 'docker-compose'],
  kubectl: ['kubectl'],
  helm: ['kubernetes-helm'],
  aws: ['awscli2'],
  gcloud: ['google-cloud-sdk'],
  wrangler: ['wrangler'],
  terraform: ['terraform'],
};

export const SETS = [
  { id: 'python3Packages', label: 'Python' },
  { id: 'nodePackages', label: 'Node.js' },
  { id: 'rubyPackages', label: 'Ruby' },
  { id: 'perlPackages', label: 'Perl' },
  { id: 'haskellPackages', label: 'Haskell' },
  { id: 'rPackages', label: 'R' },
  { id: 'luaPackages', label: 'Lua' },
  { id: 'ocamlPackages', label: 'OCaml' },
];

const logoOf = (attr: string) =>
  TOOL_LOGOS.has(attr) ? `/brands/packages/${attr}.svg` : undefined;

const bundles: NixPackage[] = [...languages, ...tools].map((item) => ({
  id: item.id,
  name: item.name,
  description: item.description,
  kind: item.kind === 'language' ? 'language' : 'tool',
  attrs: ATTRS[item.id] ?? [item.id],
  logo: item.logo,
}));

/** Every attribute as its own package, for the advanced Packages page. */
const single = (attr: string, description: string): NixPackage => ({
  id: attr,
  name: attr,
  description,
  kind: 'package',
  attrs: [attr],
});

const ALL: NixPackage[] = [
  ...bundles,
  ...libraryPackages.map(([attr, version, description]) => ({
    id: attr,
    name: attr.slice(attr.indexOf('.') + 1),
    description,
    kind: 'library' as const,
    attrs: [attr],
    version,
    set: attr.slice(0, attr.indexOf('.')),
  })),
  ...devTools.map(([attr, name, version, description, icon]) => ({
    id: attr,
    name,
    description,
    kind: 'tool' as const,
    attrs: [attr],
    version,
    icon,
    logo: logoOf(attr),
  })),
  ...otherPackages.map(([attr, version, description]) => ({
    ...single(attr, description),
    version,
    logo: logoOf(attr),
  })),
];

/** The whole catalog: bundles for the Languages and Tools pages, attributes for Packages. */
const forPackages = (): NixPackage[] => {
  const seen = new Set<string>();
  const out: NixPackage[] = [];

  for (const p of ALL) {
    for (const attr of p.attrs) {
      if (seen.has(attr)) continue;

      seen.add(attr);
      out.push(
        p.attrs.length === 1 && p.kind !== 'language' ? p : single(attr, `Part of ${p.name}`),
      );
    }
  }

  return out;
};

/** A slice of nixpkgs, searched in the browser until the daemon searches the real one. */
export function localNixPackages(): NixPackagesAdapter {
  const flat = forPackages();

  return {
    search({ text, kind, set }) {
      const q = text.trim().toLowerCase();
      const pool = kind === 'package' ? flat : ALL.filter((p) => !kind || p.kind === kind);

      return pool.filter(
        (p) =>
          (!set || p.set === set) &&
          (q === '' || `${p.id} ${p.name} ${p.description}`.toLowerCase().includes(q)),
      );
    },
    sets: () => SETS,
  };
}
