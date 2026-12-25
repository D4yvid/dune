/** What onboarding offers to install (docs/DESIGN.md §25.2). Logos: static/brands/. */
export type CatalogKind = 'engine' | 'tool' | 'language';

export type CatalogItem = {
  id: string;
  name: string;
  description: string;
  /** Served path of the official logo. */
  logo: string;
  kind: CatalogKind;
};

import type { IconName } from '../icons/paths.ts';

export type Preset = {
  id: string;
  name: string;
  description: string;
  icon: IconName;
  items: string[];
};

function item(kind: CatalogKind, id: string, name: string, description: string): CatalogItem {
  const folder = kind === 'engine' ? 'agents' : `${kind}s`;

  return { id, name, description, logo: `/brands/${folder}/${id}.svg`, kind };
}

/** Only these for now; more agents (Gemini CLI, Kimi, …) come later. */
export const agents: CatalogItem[] = [
  item('engine', 'claude-code', 'Claude Code', "Anthropic's coding agent"),
  item('engine', 'codex', 'Codex', "OpenAI's coding agent"),
  item('engine', 'antigravity', 'Antigravity', "Google's agent-first development platform"),
];

export const tools: CatalogItem[] = [
  item('tool', 'gh', 'GitHub CLI', 'Pull requests, issues and Actions (gh)'),
  item('tool', 'glab', 'GitLab CLI', 'Merge requests, issues and pipelines (glab)'),
  item('tool', 'docker', 'Docker', 'Build and run containers'),
  item('tool', 'kubectl', 'kubectl', 'Manage Kubernetes clusters'),
  item('tool', 'helm', 'Helm', 'Package and deploy Kubernetes apps'),
  item('tool', 'aws', 'AWS CLI', 'Manage Amazon Web Services'),
  item('tool', 'gcloud', 'Google Cloud CLI', 'Manage Google Cloud (gcloud)'),
  item('tool', 'wrangler', 'Cloudflare Wrangler', 'Workers, Pages, R2 and D1'),
  item('tool', 'terraform', 'Terraform', 'Infrastructure as code'),
];

export const toolPresets: Preset[] = [
  {
    id: 'web',
    name: 'Web',
    description: 'Repos and containers',
    icon: 'globe',
    items: ['gh', 'docker'],
  },
  {
    id: 'kubernetes',
    name: 'Kubernetes',
    description: 'Clusters, charts and containers',
    icon: 'ship',
    items: ['kubectl', 'helm', 'docker'],
  },
  {
    id: 'aws',
    name: 'AWS',
    description: 'Amazon Web Services and IaC',
    icon: 'cloud',
    items: ['aws', 'terraform'],
  },
  {
    id: 'gcp',
    name: 'Google Cloud',
    description: 'Google Cloud and IaC',
    icon: 'cloud-sun',
    items: ['gcloud', 'terraform'],
  },
  {
    id: 'cloudflare',
    name: 'Cloudflare',
    description: 'Workers, Pages and R2',
    icon: 'zap',
    items: ['wrangler'],
  },
  {
    id: 'infra',
    name: 'Infra',
    description: 'Terraform and the cloud CLIs',
    icon: 'server',
    items: ['terraform', 'aws', 'gcloud'],
  },
];

export const languages: CatalogItem[] = [
  item('language', 'rust', 'Rust', 'cargo, rustc and rust-analyzer'),
  item('language', 'c-cpp', 'C / C++', 'clang, cmake and clangd'),
  item('language', 'go', 'Go', 'go toolchain and gopls'),
  item('language', 'zig', 'Zig', 'zig compiler and zls'),
  item('language', 'python', 'Python', 'python, uv and a language server'),
  item('language', 'typescript', 'TypeScript / JavaScript', 'node, bun and the TS language server'),
  item('language', 'java', 'Java', 'JDK, Gradle and Maven'),
  item('language', 'kotlin', 'Kotlin', 'kotlinc and the Kotlin language server'),
  item('language', 'csharp', 'C#', '.NET SDK and a language server'),
  item('language', 'swift', 'Swift', 'swift toolchain and sourcekit-lsp'),
  item('language', 'dart', 'Dart', 'dart SDK (and Flutter)'),
  item('language', 'php', 'PHP', 'php, Composer and a language server'),
  item('language', 'ruby', 'Ruby', 'ruby, Bundler and ruby-lsp'),
  item('language', 'elixir', 'Elixir', 'elixir, Mix and a language server'),
];

export const languagePresets: Preset[] = [
  {
    id: 'web',
    name: 'Web',
    description: 'Front end and web back end',
    icon: 'globe',
    items: ['typescript', 'php'],
  },
  {
    id: 'systems',
    name: 'Systems',
    description: 'Native code close to the metal',
    icon: 'cpu',
    items: ['rust', 'c-cpp', 'zig', 'go'],
  },
  {
    id: 'mobile',
    name: 'Mobile',
    description: 'iOS, Android and Flutter',
    icon: 'smartphone',
    items: ['swift', 'kotlin', 'dart'],
  },
  {
    id: 'jvm',
    name: 'JVM',
    description: 'Java and Kotlin on the JVM',
    icon: 'coffee',
    items: ['java', 'kotlin'],
  },
  {
    id: 'data',
    name: 'Data',
    description: 'Scripts, notebooks and ML',
    icon: 'analytics',
    items: ['python'],
  },
  {
    id: 'backend',
    name: 'Backend',
    description: 'Services and APIs',
    icon: 'server',
    items: ['go', 'elixir', 'ruby'],
  },
];
