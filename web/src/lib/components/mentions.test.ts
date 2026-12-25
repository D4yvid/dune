import { expect, test } from 'vitest';
import { clubAgents } from '../adapters/workspace-seed';
import { findQuery, matching, toParts } from './mentions';

test('finds the @word at the caret', () => {
  expect(findQuery('hi @Pe', 6)).toEqual({ start: 3, query: 'Pe' });
  expect(findQuery('@', 1)).toEqual({ start: 0, query: '' });
  expect(findQuery('ask @Tony now', 9)).toEqual({ start: 4, query: 'Tony' });
});

test('no query without @ or after a space', () => {
  expect(findQuery('hello', 5)).toBeNull();
  expect(findQuery('@Pearl ', 7)).toBeNull();
  expect(findQuery('mail@host', 9)).toBeNull();
});

test('matching lists agents whose name starts with the query, case ignored', () => {
  expect(matching(clubAgents, 'pe').map((a) => a.name)).toEqual(['Pearl', 'Pentest']);
  expect(matching(clubAgents, 'zz')).toEqual([]);
});

test('turns known @Names into mention parts and leaves unknown ones as text', () => {
  expect(toParts('@Pearl go, @Nobody wait @Tony', clubAgents)).toEqual([
    { kind: 'mention', agent: 'Pearl' },
    { kind: 'text', text: ' go, @Nobody wait ' },
    { kind: 'mention', agent: 'Tony' },
  ]);

  expect(toParts('plain', clubAgents)).toEqual([{ kind: 'text', text: 'plain' }]);
});

test('an @ inside a word is not a mention', () => {
  expect(toParts('mail me@Tony.dev', clubAgents)).toEqual([
    { kind: 'text', text: 'mail me@Tony.dev' },
  ]);
});
