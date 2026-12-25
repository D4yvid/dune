import type { Hue } from '../components/hue.ts';

const TONES: Record<string, Hue> = { users: 'purple', code: 'blue', shield: 'green' };

/** A team's colour from what its icon says it does: leads, devs, quality. */
export const teamTone = (icon: string): Hue => TONES[icon] ?? 'aqua';
