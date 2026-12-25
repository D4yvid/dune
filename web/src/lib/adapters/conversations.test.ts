import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { localConversations, REPLY_MS } from './conversations';
import { localStore } from './local-store';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const NOW = new Date(2026, 11, 24, 15, 0).getTime();
const clock = () => NOW;

test('seeds four sample conversations, newest first', () => {
  const list = localConversations(localStore(null), { now: clock }).list();

  expect(list).toHaveLength(4);
  expect(list.map((c) => c.createdAt)).toEqual(
    [...list.map((c) => c.createdAt)].sort((a, b) => b - a),
  );
});

test('create titles the conversation from the first line, cut to 60', () => {
  const chats = localConversations(localStore(null), { now: clock, seed: false });
  const long = `${'x'.repeat(80)}\nsecond line`;

  expect(chats.create('codex', 'Fix the login\nmore').title).toBe('Fix the login');
  expect(chats.create('codex', long).title).toHaveLength(60);
  expect(chats.list()).toHaveLength(2);
});

test("send delivers the owner's message at once, then the agent's reply", async () => {
  const chats = localConversations(localStore(null), { now: clock, seed: false });
  const chat = chats.create('claude-code', 'hi');
  const seen: string[] = [];
  const done = chats.send(chat.id, 'hi', (m) => seen.push(m.author));

  expect(seen).toEqual(['owner']);
  await vi.advanceTimersByTimeAsync(REPLY_MS);
  await done;
  expect(seen).toEqual(['owner', 'claude-code']);
  expect(chats.messages(chat.id).map((m) => m.author)).toEqual(['owner', 'claude-code']);
});

test('messages survive a new adapter on the same store', async () => {
  const store = localStore(null);
  const chats = localConversations(store, { now: clock, seed: false });
  const chat = chats.create('codex', 'hi');
  const done = chats.send(chat.id, 'hi', () => {});
  await vi.runAllTimersAsync();
  await done;

  expect(localConversations(store, { now: clock }).messages(chat.id)).toHaveLength(2);
  expect(localConversations(store, { now: clock }).list()).toHaveLength(1);
});

test('sending to an unknown id writes nothing', async () => {
  const chats = localConversations(localStore(null), { now: clock, seed: false });
  const seen: string[] = [];

  await chats.send('nope', 'hi', (m) => seen.push(m.body));

  expect(seen).toEqual([]);
  expect(chats.messages('nope')).toEqual([]);
});

test('an unknown id gives null and no messages', () => {
  const chats = localConversations(localStore(null), { now: clock });

  expect(chats.get('nope')).toBeNull();
  expect(chats.messages('nope')).toEqual([]);
});

test('an empty store with seeding off lists nothing', () => {
  expect(localConversations(localStore(null), { now: clock, seed: false }).list()).toEqual([]);
});

test('subscribers hear about new conversations and messages until they leave', async () => {
  const chats = localConversations(localStore(null), { now: clock, seed: false });
  let heard = 0;
  const leave = chats.subscribe(() => heard++);
  const chat = chats.create('codex', 'hi');
  const done = chats.send(chat.id, 'hi', () => {});
  await vi.runAllTimersAsync();
  await done;

  expect(heard).toBe(3);
  leave();
  chats.create('codex', 'again');
  expect(heard).toBe(3);
});
