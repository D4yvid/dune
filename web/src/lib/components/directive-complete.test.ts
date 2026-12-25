import { expect, test } from 'vitest';
import { directiveAt, directiveOptions, syntaxOf } from './directive-complete.ts';
import type { Mentionable } from './mentionables.ts';

const work: Mentionable = {
  kind: 'work',
  id: 'CLUB-28',
  label: 'CLUB-28',
  icon: 'git-pull-request',
};

const node = document.createTextNode('');

test('after {!@ the list offers each directive with its syntax, then what its kind can cite', () => {
  expect(directiveAt('see {!@wor', 10)).toEqual({ start: 4, query: 'wor' });
  expect(directiveAt('\\{!@wor', 7)).toBeNull();

  const [first] = directiveOptions({ node, start: 4, end: 10, query: 'wor' }, [work]);

  expect(first?.mention.label).toBe('work-item(id: "…")');
  expect(first && syntaxOf(first.mention)).toBe('{!@work-item(id: "');

  const typed = 'see {!@work-item(id: "CL';

  expect(directiveAt(typed, typed.length)).toEqual({ start: 4, query: 'CL', kind: 'work' });
  expect(
    directiveOptions({ node, start: 4, end: typed.length, query: 'CL', kind: 'work' }, [work]).map(
      (m) => m.mention,
    ),
  ).toEqual([work]);
});
