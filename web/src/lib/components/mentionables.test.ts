import { expect, test } from 'vitest';
import { linkMentions, type Mentionable, tokenOf } from './mentionables.ts';

const tony: Mentionable = {
  kind: 'agent',
  id: 'ag_tony',
  label: 'Tony',
  icon: 'user',
  hints: { name: 'Tony' },
};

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

test('mentions are written as directives, which link back to what they cite', () => {
  expect(tokenOf(tony)).toBe('{!@agent(id: "ag_tony", name: "Tony")!}');
  expect(tokenOf(file)).toBe('{!@file(path: "app/Outbox.kt")!}');
  expect(linkMentions(`ask ${tokenOf(tony)} {!@agent(name: "Nobody")!}`, all)).toEqual([
    { text: 'ask ' },
    { mention: tony },
    { text: ' ' },
    { mention: { kind: 'agent', id: 'Nobody', label: 'Nobody', icon: 'link', missing: true } },
  ]);
});

test('an agent is cited by id, so a rename keeps the mention; its name is only a hint', () => {
  const renamed = { ...tony, label: 'Anthony', hints: { name: 'Anthony' } };

  expect(linkMentions('{!@agent(id: "ag_tony", name: "Tony")!}', [renamed])).toEqual([
    { mention: renamed },
  ]);

  expect(linkMentions('{!@agent(id: "ag_gone", name: "Gone")!}', [renamed])).toEqual([
    { mention: { kind: 'agent', id: 'ag_gone', label: 'Gone', icon: 'link', missing: true } },
  ]);
});

test('a directive nothing here can show reads as its first value, never as its syntax', () => {
  expect(linkMentions('see {!@gizmo(name: "x")!}', all)).toEqual([{ text: 'see x' }]);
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
