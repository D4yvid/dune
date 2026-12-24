import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { agents, languages, tools } from '../src/lib/onboarding/catalog.ts';
import { onDark } from './brand-logos.ts';

const LOBE = 'node_modules/@lobehub/icons-static-svg/icons';
const DEVICON = 'node_modules/devicon/icons';

/** Catalog id → source SVG (official logos; MIT packages, see static/brands/LICENSES.md). */
const SOURCES: Record<string, string> = {
  'claude-code': `${LOBE}/claudecode-color.svg`,
  codex: `${LOBE}/codex-color.svg`,
  'gemini-cli': `${LOBE}/geminicli-color.svg`,
  antigravity: `${LOBE}/antigravity-color.svg`,
  kimi: `${LOBE}/kimi-color.svg`,
  cursor: `${LOBE}/cursor.svg`,
  copilot: `${LOBE}/githubcopilot.svg`,
  opencode: `${LOBE}/opencode.svg`,
  amp: `${LOBE}/amp-color.svg`,
  'qwen-code': `${LOBE}/qwen-color.svg`,
  gh: `${DEVICON}/github/github-original.svg`,
  glab: `${DEVICON}/gitlab/gitlab-original.svg`,
  docker: `${DEVICON}/docker/docker-original.svg`,
  kubectl: `${DEVICON}/kubernetes/kubernetes-original.svg`,
  helm: `${DEVICON}/helm/helm-original.svg`,
  aws: `${DEVICON}/amazonwebservices/amazonwebservices-original.svg`,
  gcloud: `${DEVICON}/googlecloud/googlecloud-original.svg`,
  wrangler: `${DEVICON}/cloudflare/cloudflare-original.svg`,
  terraform: `${DEVICON}/terraform/terraform-original.svg`,
  rust: `${DEVICON}/rust/rust-original.svg`,
  'c-cpp': `${DEVICON}/cplusplus/cplusplus-original.svg`,
  go: `${DEVICON}/go/go-original.svg`,
  zig: `${DEVICON}/zig/zig-original.svg`,
  python: `${DEVICON}/python/python-original.svg`,
  typescript: `${DEVICON}/typescript/typescript-original.svg`,
  java: `${DEVICON}/java/java-original.svg`,
  kotlin: `${DEVICON}/kotlin/kotlin-original.svg`,
  csharp: `${DEVICON}/csharp/csharp-original.svg`,
  swift: `${DEVICON}/swift/swift-original.svg`,
  dart: `${DEVICON}/dart/dart-original.svg`,
  php: `${DEVICON}/php/php-original.svg`,
  ruby: `${DEVICON}/ruby/ruby-original.svg`,
  elixir: `${DEVICON}/elixir/elixir-original.svg`,
};

for (const entry of [...agents, ...tools, ...languages]) {
  const source = SOURCES[entry.id];

  if (!source) throw new Error(`no logo source for ${entry.id}`);

  const target = `static${entry.logo}`;
  mkdirSync(target.slice(0, target.lastIndexOf('/')), { recursive: true });
  writeFileSync(target, onDark(readFileSync(source, 'utf8')));
}

console.log('wrote brand logos to static/brands/');
