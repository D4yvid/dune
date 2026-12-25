import { expect, test } from 'vitest';
import type { Preset } from './catalog';
import { presetState, togglePreset } from './presets';

const presets: Preset[] = [
  {
    id: 'k8s',
    name: 'Kubernetes',
    description: 'k8s',
    icon: 'ship',
    items: ['kubectl', 'helm', 'docker'],
  },
  { id: 'web', name: 'Web', description: 'web', icon: 'globe', items: ['gh', 'docker'] },
];

const sorted = (set: Set<string>) => [...set].sort();

test('turning a preset on selects all its items', () => {
  expect(sorted(togglePreset(new Set(['glab']), presets, 'k8s'))).toEqual([
    'docker',
    'glab',
    'helm',
    'kubectl',
  ]);
});

test('turning a preset off keeps items another preset that is on still includes', () => {
  const both = togglePreset(togglePreset(new Set(), presets, 'k8s'), presets, 'web');

  expect(sorted(togglePreset(both, presets, 'k8s'))).toEqual(['docker', 'gh']);
});

test('turning a preset off keeps items picked by hand outside it', () => {
  const on = togglePreset(new Set(['glab']), presets, 'web');

  expect(sorted(togglePreset(on, presets, 'web'))).toEqual(['glab']);
});

test('a preset emptied by hand no longer protects its items', () => {
  // Web on, then gh and docker unchecked by hand: Web shows off.
  const web = togglePreset(new Set(), presets, 'web');
  web.delete('gh');
  web.delete('docker');
  const k8s = togglePreset(web, presets, 'k8s');

  expect(sorted(togglePreset(k8s, presets, 'k8s'))).toEqual([]);
});

test('a preset completed by hand protects its items like one turned on', () => {
  // gh and docker checked by hand: Web shows on.
  const k8s = togglePreset(new Set(['gh', 'docker']), presets, 'k8s');
  const off = togglePreset(k8s, presets, 'k8s');

  expect(sorted(off)).toEqual(['docker', 'gh']);
  const web = presets[1];

  if (!web) throw new Error('missing preset');

  expect(presetState(off, web)).toBe('on');
});

test('a preset is on, off or mixed by what is selected', () => {
  const k8s = presets[0];

  if (!k8s) throw new Error('missing preset');

  expect(presetState(new Set(['kubectl', 'helm', 'docker']), k8s)).toBe('on');
  expect(presetState(new Set(['gh']), k8s)).toBe('off');
  expect(presetState(new Set(['docker']), k8s)).toBe('mixed');
});

test('a mixed preset turns on (selects the rest) when toggled', () => {
  expect(sorted(togglePreset(new Set(['docker']), presets, 'k8s'))).toEqual([
    'docker',
    'helm',
    'kubectl',
  ]);
});

test('an unknown preset changes nothing', () => {
  expect(sorted(togglePreset(new Set(['gh']), presets, 'nope'))).toEqual(['gh']);
});
