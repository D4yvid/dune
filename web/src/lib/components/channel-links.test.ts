import { expect, test } from 'vitest';
import { linkChannels } from './channel-links.ts';

const agents = { title: 'agents', href: '/p/x/c/agents' };
const wa = { title: 'WA login flow', href: '/p/x/c/wa' };

test('a #channel becomes a link and the text around it stays', () => {
  expect(linkChannels('Opened it in #agents, see there.', [agents])).toEqual([
    { text: 'Opened it in ' },
    { channel: agents },
    { text: ', see there.' },
  ]);
});

test('titles with spaces match whole, the longest first', () => {
  const wa2 = { title: 'WA login', href: '/p/x/c/wa2' };

  expect(linkChannels('#WA login flow is up', [wa2, wa])).toEqual([
    { channel: wa },
    { text: ' is up' },
  ]);
});

test('no link inside a word or for an unknown channel', () => {
  expect(linkChannels('issue#agents and #nope', [agents])).toEqual([
    { text: 'issue#agents and #nope' },
  ]);

  expect(linkChannels('#agentsmith', [agents])).toEqual([{ text: '#agentsmith' }]);
});

test('without channels the text is one segment', () => {
  expect(linkChannels('#agents', [])).toEqual([{ text: '#agents' }]);
});
