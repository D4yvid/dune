import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { Resvg } from '@resvg/resvg-js';
import { agents, languages, tools } from '../src/lib/onboarding/catalog.ts';
import { onDark } from './brand-logos.ts';
import { pixelate } from './pixelate.ts';

/** Logos are drawn on a 16×16 pixel grid, sampled from a 64×64 render without antialiasing. */
const GRID = 16;
const RENDER = GRID * 4;

/** resvg gives premultiplied RGBA; pixelate wants straight colors. */
function straight(pixels: Uint8Array): Uint8Array {
  const out = Uint8Array.from(pixels);

  for (let at = 0; at < out.length; at += 4) {
    const alpha = out[at + 3] ?? 0;

    if (alpha === 0 || alpha === 255) continue;

    for (let i = 0; i < 3; i++)
      out[at + i] = Math.min(255, Math.round(((out[at + i] ?? 0) * 255) / alpha));
  }

  return out;
}

function pixelLogo(svg: string): string {
  const image = new Resvg(svg, {
    fitTo: { mode: 'width', value: RENDER },
    shapeRendering: 0,
  }).render();

  if (image.width !== RENDER || image.height !== RENDER)
    throw new Error('brand logos must be square');

  return pixelate(straight(image.pixels), RENDER, GRID);
}

const LOBE = 'node_modules/@lobehub/icons-static-svg/icons';
const DEVICON = 'node_modules/devicon/icons';

/** Catalog id → source SVG (official logos; MIT packages, see static/brands/LICENSES.md). */
const SOURCES: Record<string, string> = {
  'claude-code': `${LOBE}/claudecode-color.svg`,
  codex: `${LOBE}/codex-color.svg`,
  antigravity: `${LOBE}/antigravity-color.svg`,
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

/** Everyday tools from nixpkgs that have a logo, by attribute: static/brands/packages/<attr>.svg. */
const PACKAGES: Record<string, string> = {
  git: `${DEVICON}/git/git-original.svg`,
  tmux: `${DEVICON}/tmux/tmux-original.svg`,
  sqlite: `${DEVICON}/sqlite/sqlite-original.svg`,
  'android-tools': `${DEVICON}/android/android-original.svg`,
  postgresql_17: `${DEVICON}/postgresql/postgresql-original.svg`,
  redis: `${DEVICON}/redis/redis-original.svg`,
};

mkdirSync('static/brands/packages', { recursive: true });

for (const [attr, source] of Object.entries(PACKAGES))
  writeFileSync(
    `static/brands/packages/${attr}.svg`,
    pixelLogo(onDark(readFileSync(source, 'utf8'))),
  );

for (const entry of [...agents, ...tools, ...languages]) {
  const source = SOURCES[entry.id];

  if (!source) throw new Error(`no logo source for ${entry.id}`);

  const target = `static${entry.logo}`;
  mkdirSync(target.slice(0, target.lastIndexOf('/')), { recursive: true });
  writeFileSync(target, pixelLogo(onDark(readFileSync(source, 'utf8'))));
}

console.log('wrote brand logos to static/brands/');
