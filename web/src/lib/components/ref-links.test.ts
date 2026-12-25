import { expect, test } from 'vitest';
import { linkRefs } from './ref-links.ts';

const ref = { id: 'CLUB-28', title: 'Outbox drains twice', href: '/p/club-device/w/CLUB-28' };

test('a known id becomes a ref; an unknown one stays text', () => {
  expect(linkRefs('see CLUB-28 and CLUB-99.', [ref])).toEqual([
    { text: 'see ' },
    { ref },
    { text: ' and CLUB-99.' },
  ]);
});

test('text without refs comes back whole', () => {
  expect(linkRefs('nothing here', [])).toEqual([{ text: 'nothing here' }]);
});
