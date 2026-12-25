import type { TeamTone } from '../components/TeamGroup.svelte';

const TONES: Record<string, TeamTone> = { users: 'purple', code: 'blue', shield: 'green' };

/** A team's colour from what its icon says it does: leads, devs, quality. */
export const teamTone = (icon: string): TeamTone => TONES[icon] ?? 'aqua';
