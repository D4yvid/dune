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

export type Preset = { id: string; name: string; items: string[] };

function item(kind: CatalogKind, id: string, name: string, description: string): CatalogItem {
  const folder = kind === 'engine' ? 'agents' : `${kind}s`;

  return { id, name, description, logo: `/brands/${folder}/${id}.svg`, kind };
}

export const agents: CatalogItem[] = [
  item('engine', 'claude-code', 'Claude Code', "Anthropic's coding agent"),
  item('engine', 'codex', 'Codex', "OpenAI's coding agent"),
  item('engine', 'gemini-cli', 'Gemini CLI', "Google's coding agent for the terminal"),
  item('engine', 'antigravity', 'Antigravity', "Google's agent-first development platform"),
  item('engine', 'kimi', 'Kimi CLI', "Moonshot AI's coding agent"),
  item('engine', 'cursor', 'Cursor CLI', "Cursor's agent for the terminal"),
  item('engine', 'copilot', 'GitHub Copilot CLI', "GitHub's coding agent for the terminal"),
  item('engine', 'opencode', 'OpenCode', 'Open source coding agent'),
  item('engine', 'amp', 'Amp', "Sourcegraph's coding agent"),
  item('engine', 'qwen-code', 'Qwen Code', "Alibaba's coding agent"),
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
  { id: 'web', name: 'Web', items: ['gh', 'docker'] },
  { id: 'kubernetes', name: 'Kubernetes', items: ['kubectl', 'helm', 'docker'] },
  { id: 'aws', name: 'AWS', items: ['aws', 'terraform'] },
  { id: 'gcp', name: 'Google Cloud', items: ['gcloud', 'terraform'] },
  { id: 'cloudflare', name: 'Cloudflare', items: ['wrangler'] },
  { id: 'infra', name: 'Infra', items: ['terraform', 'aws', 'gcloud'] },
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
  { id: 'web', name: 'Web', items: ['typescript', 'php'] },
  { id: 'systems', name: 'Systems', items: ['rust', 'c-cpp', 'zig', 'go'] },
  { id: 'mobile', name: 'Mobile', items: ['swift', 'kotlin', 'dart'] },
  { id: 'jvm', name: 'JVM', items: ['java', 'kotlin'] },
  { id: 'data', name: 'Data', items: ['python'] },
];
