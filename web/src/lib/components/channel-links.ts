/** A channel a message can name as #title. */
export type ChannelLink = { title: string; href: string };
export type Segment = { text: string } | { channel: ChannelLink };

const escapeRegExp = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Splits text at each #title of a known channel: at a word start, the longest title first. */
export function linkChannels(text: string, channels: ChannelLink[]): Segment[] {
  if (channels.length === 0) return [{ text }];

  const byLength = [...channels].sort((a, b) => b.title.length - a.title.length);
  const pattern = new RegExp(
    `(?<=^|\\s)#(${byLength.map((c) => escapeRegExp(c.title)).join('|')})(?![\\w-])`,
    'g',
  );

  const segments: Segment[] = [];
  let last = 0;

  for (const match of text.matchAll(pattern)) {
    const channel = byLength.find((c) => c.title === match[1]);

    if (!channel) continue;

    if (match.index > last) segments.push({ text: text.slice(last, match.index) });

    segments.push({ channel });
    last = match.index + match[0].length;
  }

  if (last < text.length) segments.push({ text: text.slice(last) });

  return segments;
}
