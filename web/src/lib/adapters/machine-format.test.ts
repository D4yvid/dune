import { describe, expect, it } from 'vitest';
import { parseMachine, parseMachines } from './machine-format.ts';
import { dependsOn, movesOf } from './state-machines.ts';

const meta = (id: string) => ({ id, projectId: 'p', docId: id });

const link = `# DeviceLogin.link

Links the device.

- type: LinkState
- source: app/DeviceLogin.kt:3
- initial: idle

## States

- idle: not linked
- linking
- linked [runs Outbox.state]: live
- expired [failure]: ran out

## Transitions

- idle -> linking: on start, when AdbBridge.state is online
- linking -> linked: on code
- linking -> expired: after 60s
- * -> idle: on AdbBridge.state -> offline

## Notes

Anything goes here.
`;

describe('parseMachine', () => {
  const m = parseMachine(link, meta('link'));

  it('reads the title, fields and description', () => {
    expect(m).toMatchObject({
      name: 'DeviceLogin.link',
      owner: 'DeviceLogin',
      field: 'link',
      typeName: 'LinkState',
      file: 'app/DeviceLogin.kt',
      line: 3,
      initial: 'idle',
      description: 'Links the device.',
      problems: [],
    });
  });

  it('reads states with their flags', () => {
    expect(m.states.map((s) => [s.name, s.final, s.failure, s.runs])).toEqual([
      ['idle', false, false, null],
      ['linking', false, false, null],
      ['linked', false, false, 'Outbox.state'],
      ['expired', true, true, null],
    ]);
  });

  it('reads events, guards, timers and moves that follow another machine', () => {
    expect(m.transitions[0]).toEqual({
      from: 'idle',
      to: 'linking',
      triggers: [{ kind: 'event', name: 'start' }],
      guards: [{ machine: 'AdbBridge.state', state: 'online' }],
    });

    expect(m.transitions[2]?.triggers).toEqual([{ kind: 'after', duration: '60s' }]);
    expect(m.transitions[3]?.triggers).toEqual([
      { kind: 'follows', machine: 'AdbBridge.state', state: 'offline' },
    ]);
  });

  it('spreads * over the states that are not final', () => {
    expect(
      movesOf(m)
        .filter((mv) => mv.to === 'idle')
        .map((mv) => mv.from),
    ).toEqual(['linking', 'linked']);
  });

  it('lists the machines it leans on', () => {
    expect(dependsOn(m)).toEqual(['AdbBridge.state', 'Outbox.state']);
  });

  it('names what is wrong', () => {
    const bad = parseMachine(
      '# Bad\n\n## States\n\n- a [final]\n\n## Transitions\n\n- a -> b: on go\n- a -> a: sometimes\n',
      meta('bad'),
    );

    expect(bad.problems).toEqual([
      'Unknown clause "sometimes" in a -> a',
      'Unknown state "b" in a -> b',
      'a is final but moves to b',
      'a is final but moves to a',
      'The title must be Owner.field',
    ]);
  });
});

describe('parseMachines', () => {
  it('flags machines and states that do not exist', () => {
    const [m] = parseMachines([{ markdown: link, meta: meta('link') }]);

    expect(m?.problems).toContain('Unknown machine AdbBridge.state');
    expect(m?.problems).toContain('Unknown machine Outbox.state');
  });
});
