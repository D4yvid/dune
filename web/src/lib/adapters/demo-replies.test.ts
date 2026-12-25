import { expect, test } from 'vitest';
import type { Message } from '../proto/index.ts';
import { simulateReplies } from './demo-replies.ts';

test('each mentioned agent marks the message read and answers Beleza, in turn', () => {
  const posted: Message = {
    id: 'm1',
    thread_id: 't1',
    author: 'owner',
    at: 0,
    parts: [
      { kind: 'mention', agent: 'Tony' },
      { kind: 'text', text: ' and ' },
      { kind: 'mention', agent: 'Saul' },
    ],
    seen_by: [],
  };

  let list: Message[] = [posted];
  const timers: [() => void, number][] = [];

  simulateReplies(
    posted,
    (edit) => (list = edit(list)),
    () => 5,
    (run, ms) => timers.push([run, ms]),
  );

  expect(timers.map(([, ms]) => ms)).toEqual([900, 1600]);
  for (const [run] of timers) run();

  expect(list[0]?.seen_by).toEqual(['Tony', 'Saul']);
  expect(list.slice(1).map((m) => [m.author, m.parts])).toEqual([
    ['Tony', [{ kind: 'text', text: 'Beleza' }]],
    ['Saul', [{ kind: 'text', text: 'Beleza' }]],
  ]);
});
