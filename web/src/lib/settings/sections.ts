import type { IconName } from '../icons/paths.ts';

export type SectionId = 'account' | 'agents' | 'tools' | 'machines' | 'appearance' | 'about';

export type Section = { id: SectionId; title: string; icon: IconName };

export const SECTIONS: Section[] = [
  { id: 'account', title: 'Account', icon: 'user' },
  { id: 'agents', title: 'Agents', icon: 'robot' },
  { id: 'tools', title: 'Tools & languages', icon: 'tools' },
  { id: 'machines', title: 'Machines', icon: 'server' },
  { id: 'appearance', title: 'Appearance', icon: 'sliders' },
  { id: 'about', title: 'About', icon: 'info-box' },
];

export const section = (id: string): Section | null => SECTIONS.find((s) => s.id === id) ?? null;
