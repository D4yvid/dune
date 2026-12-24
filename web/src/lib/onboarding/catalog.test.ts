import { existsSync } from 'node:fs';
import { describe, expect, test } from 'vitest';
import {
  agents,
  type CatalogItem,
  languagePresets,
  languages,
  type Preset,
  toolPresets,
  tools,
} from './catalog';

const lists: [string, CatalogItem[], Preset[]][] = [
  ['agents', agents, []],
  ['tools', tools, toolPresets],
  ['languages', languages, languagePresets],
];

describe.each(lists)('%s catalog', (_name, items, presets) => {
  test('every item has a logo file shipped in static/', () => {
    for (const item of items) expect(existsSync(`static${item.logo}`), item.logo).toBe(true);
  });

  test('ids are unique', () => {
    expect(new Set(items.map((item) => item.id)).size).toBe(items.length);
  });

  test('every preset names items that exist', () => {
    const ids = new Set(items.map((item) => item.id));

    for (const preset of presets)
      for (const id of preset.items) expect(ids.has(id), `${preset.id}: ${id}`).toBe(true);
  });

  test('every item has a name and a short description', () => {
    for (const item of items) {
      expect(item.name.length).toBeGreaterThan(0);
      expect(item.description.length).toBeGreaterThan(0);
      expect(item.description.length).toBeLessThanOrEqual(60);
    }
  });
});

test('the agents, tools and languages from the spec are there', () => {
  // For now only these three; the other agents come later.
  expect(agents.map((item) => item.id)).toEqual(['claude-code', 'codex', 'antigravity']);

  expect(tools.map((item) => item.id)).toEqual(
    expect.arrayContaining([
      'gh',
      'glab',
      'docker',
      'kubectl',
      'aws',
      'terraform',
      'wrangler',
      'gcloud',
    ]),
  );

  expect(languages.map((item) => item.id)).toEqual(
    expect.arrayContaining([
      'rust',
      'c-cpp',
      'python',
      'typescript',
      'java',
      'kotlin',
      'csharp',
      'swift',
      'php',
    ]),
  );
});
