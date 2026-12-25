import { expect, test } from 'vitest';
import { type Mentionable, linkMentions, searchMentionables, tokenOf } from './mentionables.ts';

const tony: Mentionable = { kind: 'agent', id: 'Tony', label: 'Tony', icon: 'user' };
const item: Mentionable = {
  kind: 'work',
  id: 'CLUB-28',
  label: 'CLUB-28',
  detail: 'Outbox drains twice',
  icon: 'git-pull-request',
};

const file: Mentionable = {
  kind: 'file',
  id: 'app/Outbox.kt',
  label: 'Outbox.kt',
  icon: 'file-text',
};

const all = [tony, item, file];

test('agents are written by name, everything else as @kind:id', () => {
  expect(tokenOf(tony)).toBe('@Tony');
  expect(tokenOf(file)).toBe('@file:app/Outbox.kt');
});

test('tokens, agent names and bare work item ids become mentions; trailing punctuation stays text', () => {
  expect(linkMentions('ask @Tony about @file:app/Outbox.kt, see CLUB-28.', all)).toEqual([
    { text: 'ask ' },
    { mention: tony },
    { text: ' about ' },
    { mention: file },
    { text: ', see ' },
    { mention: item },
    { text: '.' },
  ]);
});

test('unknown tokens stay text', () => {
  expect(linkMentions('@Nobody and @file:missing.kt', all)).toEqual([
    { text: '@Nobody and @file:missing.kt' },
  ]);
});

test('search matches labels and tokens, prefix matches first, grouped by kind', () => {
  expect(searchMentionables(all, 'out')).toEqual([file]);
  expect(searchMentionables(all, 'work:')).toEqual([item]);
  expect(searchMentionables(all, '').map((m) => m.kind)).toEqual(['agent', 'work', 'file']);
});

test('search also finds the letters of the query in order, after prefix and substring matches', () => {
  const machine: Mentionable = {
    kind: 'machine',
    id: 'whatsapp-status',
    label: 'WhatsappMessage.status',
    icon: 'algorithm',
  };

  expect(searchMentionables([machine, file], 'WhaStat')).toEqual([machine]);
  expect(searchMentionables([machine, file], 'zzq')).toEqual([]);
});
