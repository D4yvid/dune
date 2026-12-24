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

test('turning a preset on selects all its items', () => {
  const next = togglePreset(new Set(['glab']), presets, new Set(), 'k8s');

  expect([...next.selected].sort()).toEqual(['docker', 'glab', 'helm', 'kubectl']);
  expect([...next.active]).toEqual(['k8s']);
});

test('turning a preset off keeps items another active preset still includes', () => {
  const on = togglePreset(new Set(), presets, new Set(), 'k8s');
  const both = togglePreset(on.selected, presets, on.active, 'web');
  const off = togglePreset(both.selected, presets, both.active, 'k8s');

  expect([...off.selected].sort()).toEqual(['docker', 'gh']);
  expect([...off.active]).toEqual(['web']);
});

test('turning a preset off keeps items picked by hand outside it', () => {
  const on = togglePreset(new Set(['glab']), presets, new Set(), 'web');
  const off = togglePreset(on.selected, presets, on.active, 'web');

  expect([...off.selected]).toEqual(['glab']);
});

test('a preset is on, off or mixed by what is selected', () => {
  const k8s = presets[0];

  if (!k8s) throw new Error('missing preset');

  expect(presetState(new Set(['kubectl', 'helm', 'docker']), k8s)).toBe('on');
  expect(presetState(new Set(['gh']), k8s)).toBe('off');
  expect(presetState(new Set(['docker']), k8s)).toBe('mixed');
});

test('a mixed preset turns on (selects the rest) when toggled', () => {
  const next = togglePreset(new Set(['docker']), presets, new Set(), 'k8s');

  expect([...next.selected].sort()).toEqual(['docker', 'helm', 'kubectl']);
});

test('an unknown preset changes nothing', () => {
  const next = togglePreset(new Set(['gh']), presets, new Set(), 'nope');

  expect([...next.selected]).toEqual(['gh']);
});
