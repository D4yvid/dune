import type { Preset } from './catalog.ts';

export type PresetState = 'on' | 'off' | 'mixed';

/** On when all its items are selected, off when none are, mixed otherwise. */
export function presetState(selected: ReadonlySet<string>, preset: Preset): PresetState {
  const count = preset.items.filter((id) => selected.has(id)).length;

  if (count === 0) return 'off';

  return count === preset.items.length ? 'on' : 'mixed';
}

/**
 * Toggles a preset. A preset that is not fully on turns on and selects all its
 * items. A preset that is on turns off and clears only the items no other
 * active preset still includes; items picked by hand outside it stay.
 */
export function togglePreset(
  selected: ReadonlySet<string>,
  presets: readonly Preset[],
  active: ReadonlySet<string>,
  id: string,
): { selected: Set<string>; active: Set<string> } {
  const nextSelected = new Set(selected);
  const nextActive = new Set(active);
  const preset = presets.find((candidate) => candidate.id === id);

  if (!preset) return { selected: nextSelected, active: nextActive };

  if (presetState(selected, preset) !== 'on') {
    for (const item of preset.items) nextSelected.add(item);
    nextActive.add(id);

    return { selected: nextSelected, active: nextActive };
  }

  nextActive.delete(id);
  const kept = new Set(
    presets.filter((other) => nextActive.has(other.id)).flatMap((other) => other.items),
  );

  for (const item of preset.items) {
    if (!kept.has(item)) nextSelected.delete(item);
  }

  return { selected: nextSelected, active: nextActive };
}
