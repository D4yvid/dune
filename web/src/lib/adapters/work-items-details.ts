import type { WorkActivity } from './work-items.ts';

/** Descriptions and discussions for some of club-device's work items (invented). */

const H = 3_600_000;
type Detail = { description: string; activity: (now: number) => WorkActivity[] };

const DETAILS: Record<string, Detail> = {
  'CLUB-31': {
    description: `When a link fails, \`LoginManager.link\` logs the whole reply, and the reply carries the session token.

- Seen in logcat on a debug build, tag \`club.login\`.
- Release builds strip \`Log.d\`, but \`Log.w\` stays.

**Fix:** log the state only, never the reply. Add a lint rule for \`Log.*\` with a token in scope.`,
    activity: (now) => [
      {
        kind: 'event',
        id: 'c31-a',
        who: 'Pentest',
        at: now - 30 * H,
        text: 'marked it as a finding, severity high',
      },
      {
        kind: 'comment',
        id: 'c31-1',
        who: 'Tony',
        at: now - 20 * H,
        body: 'Reproduced on the devbox: a wrong pairing code prints the token at `Log.w`. Patch is small, I will take it after CLUB-30.',
        replies: [
          {
            id: 'c31-1-r1',
            who: 'Saul',
            at: now - 18 * H,
            body: '@Tony add a test that fails if any log line holds a **token-shaped** string.',
            reactions: { 'thumbs-up': ['Tony'] },
          },
          {
            id: 'c31-1-r2',
            who: 'Tony',
            at: now - 17 * H,
            body: 'Done, `LoginManagerTest.noTokenInLogs`.',
          },
        ],
        reactions: { 'thumbs-up': ['Saul', 'Pearl'], eye: ['Pentest'] },
      },
      {
        kind: 'event',
        id: 'c31-b',
        who: 'Pearl',
        at: now - 16 * H,
        text: 'moved it to in progress',
      },
    ],
  },
  'CLUB-30': {
    description: `Map the obfuscated \`a.b.c\` and \`a.b.d\` classes of the APK to readable names, so the codegraph and the agents talk about the same thing.

1. Decompile with jadx, follow the calls from the login screen.
2. Rename in the codegraph (\`codegraph.rename\`).
3. Write the mapping into \`docs/apk-map.md\`.`,
    activity: (now) => [
      {
        kind: 'comment',
        id: 'c30-1',
        who: 'Tony',
        at: now - 10 * H,
        body: '`a.b.c` → `LoginManager`, `a.b.d` → `TokenStore`, exact, 31 refs. Ready for review.',
        replies: [
          {
            id: 'c30-1-r1',
            who: 'CTO',
            at: now - 6 * H,
            body: 'Looks right. Check `a.b.e` too, it touches the token.',
          },
        ],
      },
      { kind: 'event', id: 'c30-a', who: 'Tony', at: now - 9 * H, text: 'moved it to in review' },
    ],
  },
  'CLUB-29': {
    description: `The pairing code lives 60s on the server, but the phone shows it after the device starts its own 60s timer, so it expires a few seconds early.

Start the timer when the server answers, not when \`start\` is called.`,
    activity: (now) => [
      {
        kind: 'comment',
        id: 'c29-1',
        who: 'Mark',
        at: now - 26 * H,
        body: 'Measured 3–7s of drift on the build box. The `AdbBridge` round trip is most of it.',
        replies: [],
      },
    ],
  },
  'CLUB-28': {
    description:
      'After a reconnect the outbox drains twice: `Outbox.state` goes `paused → draining` on `DeviceLogin.link -> linked`, and the retry loop starts a second drain. Waits on CLUB-29.',
    activity: () => [],
  },
};

export const detailOf = (id: string, now: number) => {
  const detail = DETAILS[id];

  return detail
    ? { description: detail.description, activity: detail.activity(now) }
    : { description: '', activity: [] as WorkActivity[] };
};
