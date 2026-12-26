import type { LocalStore } from './local-store.ts';
import { newId } from './new-id.ts';

/** What an agent remembers (lessons it learned) or was told (its standing instructions). */
export type NoteKind = 'memory' | 'instruction';

export type AgentNote = {
  id: string;
  agent: string;
  kind: NoteKind;
  /** The project it belongs to; null for every project. */
  projectId: string | null;
  text: string;
  at: number;
};

export type AgentNotesAdapter = {
  list(agent: string, kind: NoteKind): AgentNote[];
  add(note: Omit<AgentNote, 'id' | 'at'>): void;
  edit(id: string, text: string): void;
  remove(id: string): void;
  subscribe(listener: () => void): () => void;
};

const KEY = 'dune.agent-notes';
const DAY = 86_400_000;
const T0 = Date.UTC(2026, 11, 20);

const seed = (
  agent: string,
  kind: NoteKind,
  projectId: string | null,
  text: string,
  daysAgo: number,
): AgentNote => ({
  id: `seed-${agent}-${kind}-${daysAgo}`,
  agent,
  kind,
  projectId,
  text,
  at: T0 - daysAgo * DAY,
});

const SEED: AgentNote[] = [
  seed(
    'Tony',
    'memory',
    'club-device',
    'The WA login screen changes layout after the QR code expires; wait for the "Link with phone number" button again.',
    1,
  ),
  seed(
    'Tony',
    'memory',
    'club-device',
    'adb over Wi-Fi drops after the phone sleeps; run `adb connect` again before a test.',
    3,
  ),
  seed(
    'Tony',
    'memory',
    null,
    'The owner prefers small commits with Conventional Commit messages.',
    9,
  ),
  seed('Tony', 'instruction', 'club-device', 'Never log the phone number or the pairing code.', 2),
  seed('Tony', 'instruction', null, 'Write tests first; keep files under 300 lines.', 12),
  seed(
    'Pearl',
    'memory',
    'club-device',
    'Docs live in docs/; state machines in docs/machines/.',
    4,
  ),
  seed('Pearl', 'instruction', null, 'Summarise each day in the log book before 18:00.', 6),
];

/** Agents' memories and instructions, in the browser until the daemon has `agent.notes.*`. */
export function localAgentNotes(store: LocalStore): AgentNotesAdapter {
  const listeners = new Set<() => void>();
  const all = () => store.get<AgentNote[]>(KEY) ?? SEED;
  const save = (notes: AgentNote[]) => {
    store.set(KEY, notes);

    for (const listener of listeners) listener();
  };

  return {
    list: (agent, kind) =>
      all()
        .filter((n) => n.agent === agent && n.kind === kind)
        .toSorted((a, b) => b.at - a.at),
    add: (note) => save([...all(), { ...note, id: newId(), at: Date.now() }]),
    edit: (id, text) => save(all().map((n) => (n.id === id ? { ...n, text, at: Date.now() } : n))),
    remove: (id) => save(all().filter((n) => n.id !== id)),
    subscribe(listener) {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
  };
}
