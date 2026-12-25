import { expect, test } from 'vitest';
import { matchText, searchMentionables } from './mention-search.ts';
import type { Mentionable } from './mentionables.ts';

const tony: Mentionable = { kind: 'agent', id: 'Tony', label: 'Tony', icon: 'user' };
const item: Mentionable = {
  kind: 'work',
  id: 'CLUB-28',
  label: 'CLUB-28',
  icon: 'git-pull-request',
};

const file: Mentionable = {
  kind: 'file',
  id: 'app/WhatsappMessage.kt',
  label: 'WhatsappMessage.kt',
  icon: 'file-text',
};

const machine: Mentionable = {
  kind: 'machine',
  id: 'whatsapp-status',
  label: 'WhatsappMessage.status',
  icon: 'algorithm',
};

const state: Mentionable = {
  kind: 'state',
  id: 'MessageStatus.SENT',
  label: 'MessageStatus.SENT',
  icon: 'circle',
};

const all = [tony, item, file, machine, state];
const labels = (query: string) => searchMentionables(all, query).map((m) => m.mention.label);

test('prefix and substring matches mark the characters that matched', () => {
  expect(matchText('wha', 'WhatsappMessage')?.hits).toEqual([0, 1, 2]);
  expect(matchText('msg', 'WhatsappMessage')?.hits).toEqual([8, 10, 13]);
});

test('letters in order find a label, with a slip allowed in a long query', () => {
  expect(labels('WhaState')).toContain('WhatsappMessage.status');
  expect(labels('zzqx')).toEqual([]);
});

test('a leading category narrows to its kind: by title, word or initials', () => {
  expect(labels('StaWhaState')[0]).toBe('WhatsappMessage.status');
  expect(labels('SMWha')).toEqual(['WhatsappMessage.status']);
  expect(labels('Files')).toEqual(['WhatsappMessage.kt']);
  expect(labels('work:club')).toEqual(['CLUB-28']);
});

test('results come grouped by kind, the best group first', () => {
  expect(searchMentionables(all, '').map((m) => m.mention.kind)).toEqual([
    'agent',
    'work',
    'file',
    'machine',
    'state',
  ]);

  expect(labels('tony')).toEqual(['Tony']);
});
