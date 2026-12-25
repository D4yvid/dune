import { expect, test } from 'vitest';
import { localStore } from './local-store';
import { localWorkspace } from './workspace';

const fresh = () => localWorkspace(localStore(null), { now: () => 1_798_000_000_000 });

test('projects carry pending counts from the inbox', () => {
  const pending = Object.fromEntries(
    fresh()
      .projects()
      .map((p) => [p.id, p.pending_for_owner]),
  );

  expect(pending).toEqual({ 'club-device': 1, dune: 1, infra: 1 });
});

test('club-device has its v9 team, channel, threads and closed count', () => {
  const ws = fresh();
  const names = ws.agents('club-device').map((a) => a.name);
  const threads = ws.threads('club-device');
  const channel = threads.find((t) => t.parent === null && t.kind !== 'direct');

  expect(names).toEqual(
    expect.arrayContaining([
      'Pearl',
      'Tony',
      'Mark',
      'Leo',
      'Owen',
      'Hugo',
      'John',
      'Saul',
      'CEO',
      'CTO',
      'Pentest',
    ]),
  );

  expect(names).toHaveLength(11);
  expect(channel?.title).toBe('agents');
  expect(threads.filter((t) => t.parent === channel?.id).map((t) => t.title)).toEqual([
    'WA login flow',
    'fuzz adb bridge',
  ]);

  expect(ws.closedCount(channel?.id ?? '')).toBe(14);
  expect(ws.teams('club-device').find((t) => t.lead === 'Pearl')).toBeDefined();
});

test('the WA login thread holds the six v9 messages in order', () => {
  const ws = fresh();
  const thread = ws.threads('club-device').find((t) => t.title === 'WA login flow');
  const messages = ws.messages(thread?.id ?? '');

  expect(messages.map((m) => m.author)).toEqual([
    'Pearl',
    'CEO',
    'CTO',
    'Tony',
    'Saul',
    'Pearl',
    'Mark',
  ]);

  expect(messages[0]?.seen_by).toEqual(['CEO', 'CTO', 'Tony', 'Saul', 'Mark']);
  expect(messages[3]?.parts).toContainEqual(
    expect.objectContaining({ kind: 'tool_call', name: 'codegraph.rename', status: 'done' }),
  );

  expect(messages[5]?.parts).toContainEqual(
    expect.objectContaining({ kind: 'approval', title: 'plan v2: WA login flow', doc: 'plan-v2' }),
  );
});

test("approve marks the message approved, clears its inbox item, drops the project's pending count and notifies", () => {
  const ws = fresh();
  const item = ws.inbox().find((i) => i.project_id === 'club-device');
  let heard = 0;
  ws.subscribe(() => heard++);

  ws.approve(item?.message_id ?? '');

  expect(ws.approvalState(item?.message_id ?? '')).toBe('approved');
  expect(ws.inbox().some((i) => i.id === item?.id)).toBe(false);
  expect(ws.project('club-device')?.pending_for_owner).toBe(0);
  expect(heard).toBe(1);
});

test('post appends an owner message, notifies, and survives a new adapter on the same store', () => {
  const store = localStore(null);
  const ws = localWorkspace(store);
  const thread = ws.threads('dune')[0];
  let heard = 0;
  ws.subscribe(() => heard++);

  const message = ws.post(thread?.id ?? '', [{ kind: 'text', text: 'ship it' }]);

  expect(message.author).toBe('owner');
  expect(heard).toBe(1);
  expect(
    localWorkspace(store)
      .messages(thread?.id ?? '')
      .at(-1)?.parts,
  ).toEqual([{ kind: 'text', text: 'ship it' }]);
});

test('approvals survive a new adapter on the same store', () => {
  const store = localStore(null);
  const item = localWorkspace(store).inbox()[0];
  localWorkspace(store).approve(item?.message_id ?? '');

  expect(localWorkspace(store).inbox()).toHaveLength(2);
});

test('unknown ids give null or empty lists', () => {
  const ws = fresh();

  expect(ws.project('nope')).toBeNull();
  expect(ws.teams('nope')).toEqual([]);
  expect(ws.threads('nope')).toEqual([]);
  expect(ws.messages('nope')).toEqual([]);
  expect(ws.docs('nope')).toEqual([]);
  expect(ws.closedCount('nope')).toBe(0);
  expect(ws.approvalState('nope')).toBe('pending');
});

test('club-device has its views, docs, skills and symbols', () => {
  const ws = fresh();

  expect(ws.views('club-device').map((v) => v.title)).toEqual([
    'device live',
    'test board',
    'design: login',
  ]);

  expect(ws.docs('club-device').map((d) => d.title)).toEqual([
    'plan v2: WA login',
    'spec: WA login',
    'Log book',
    'WhatsappMessage.status',
    'Outbox.state',
    'DeviceLogin.link',
    'AdbBridge.state',
  ]);

  expect(ws.docs('club-device')[0]?.approval).not.toBeNull();
  expect(ws.skills('club-device')).toHaveLength(7);
  expect(ws.symbols('club-device').map((s) => s.name)).toEqual(
    expect.arrayContaining(['LoginManager', 'TokenStore']),
  );
});

test('the inbox narrows to one project', () => {
  const ws = fresh();

  expect(ws.inbox('dune').map((i) => i.project_id)).toEqual(['dune']);
  expect(ws.inbox()).toHaveLength(3);
});

test('every project has a Chat with the orchestrator, ahead of its channels', () => {
  const ws = fresh();

  for (const project of ws.projects()) {
    const [first] = ws.threads(project.id);

    expect(first).toMatchObject({ title: 'Chat', kind: 'direct', parent: null });
  }
});

test('each agent engine reports its 5-hour and weekly limits', () => {
  const limits = fresh().limits();

  expect(limits.map((l) => l.engine)).toEqual(['claude-code', 'codex', 'antigravity']);
  for (const limit of limits) {
    expect(limit.session.pct).toBeGreaterThanOrEqual(0);
    expect(limit.week.resetsAt).toBeGreaterThan(limit.session.resetsAt);
  }
});
