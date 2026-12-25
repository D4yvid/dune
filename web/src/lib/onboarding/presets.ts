import type { Preset } from './catalog.ts';

export type PresetState = 'on' | 'off' | 'mixed';

/** On when all its items are selected, off when none are, mixed otherwise. */
export function presetState(selected: ReadonlySet<string>, preset: Preset): PresetState {
  const count = preset.items.filter((id) => selected.has(id)).length;

  if (count === 0) return 'off';

  return count === preset.items.length ? 'on' : 'mixed';
}

/**
 * Toggles a preset. A preset that is not fully on selects all its items. A
 * preset that is on clears only the items no other preset that is on (by what
 * is selected, as the tiles show) still includes; items picked by hand
 * outside it stay.
 */
export function togglePreset(
  selected: ReadonlySet<string>,
  presets: readonly Preset[],
  id: string,
): Set<string> {
  const next = new Set(selected);
  const preset = presets.find((candidate) => candidate.id === id);

  if (!preset) return next;

  if (presetState(selected, preset) !== 'on') {
    for (const item of preset.items) next.add(item);

    return next;
  }

  const kept = new Set(
    presets
      .filter((other) => other.id !== id && presetState(selected, other) === 'on')
      .flatMap((other) => other.items),
  );

  for (const item of preset.items) {
    if (!kept.has(item)) next.delete(item);
  }

  return next;
}
