import type { DocCommit } from './workspace.ts';
import { at } from './workspace-seed.ts';

/** Git history of club-device's docs; each commit names its agent in an Agent-used trailer (invented). */

const commit = (
  sha: string,
  message: string,
  agent: string,
  engine: string,
  time: number,
  added: number,
  removed: number,
): DocCommit => ({ sha, message, agent, engine, at: time, added, removed });

const day = (d: number, hour: number, minute: number) => at(hour, minute) - (24 - d) * 86_400_000;

export const docHistory: Record<string, DocCommit[]> = {
  'plan-v2': [
    commit(
      'a41c9e2',
      'docs: plan v2 with the Keystore change',
      'Pearl',
      'claude-code',
      at(16, 40),
      18,
      6,
    ),
    commit(
      '7d03b1f',
      'docs: add the CTO risk notes to the plan',
      'CTO',
      'claude-code',
      at(16, 25),
      5,
      0,
    ),
    commit(
      '19be4c0',
      'docs: first plan for the WA login flow',
      'Pearl',
      'claude-code',
      at(16, 22),
      24,
      0,
    ),
  ],
  'spec-wa-login': [
    commit('c2f8a10', 'docs: tokens never on disk in clear', 'Saul', 'codex', at(16, 37), 1, 0),
    commit('5e61d77', 'docs: spec for the WA login', 'Pearl', 'claude-code', day(23, 11, 4), 6, 0),
  ],
  logbook: [
    commit(
      'e90d2b4',
      'docs(logbook): Tony renamed the login classes',
      'Tony',
      'claude-code',
      at(16, 31),
      1,
      0,
    ),
    commit(
      '0b7f3aa',
      'docs(logbook): start the logbook',
      'Pearl',
      'claude-code',
      day(20, 9, 15),
      3,
      0,
    ),
  ],
  'state-machines': [
    commit(
      '3c1d5e8',
      'docs: link states for the login',
      'Tony',
      'claude-code',
      day(22, 14, 50),
      4,
      0,
    ),
  ],
};
