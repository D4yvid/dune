import type { FileNode, StateMachine, Worktree } from './workspace.ts';

/** club-device's checkout and the worktrees its agents work in (invented). */

const file = (path: string): FileNode => ({ name: path.split('/').at(-1) ?? path, path });
const dir = (path: string, children: FileNode[]): FileNode => ({
  name: path.split('/').at(-1) ?? path,
  path,
  children,
});

export const clubFiles: FileNode[] = [
  dir('app', [
    dir('app/src', [
      dir('app/src/main', [
        dir('app/src/main/java/club/device', [
          dir('app/src/main/java/club/device/login', [
            file('app/src/main/java/club/device/login/LoginManager.kt'),
            file('app/src/main/java/club/device/login/TokenStore.kt'),
            file('app/src/main/java/club/device/login/LinkState.kt'),
          ]),
          dir('app/src/main/java/club/device/adb', [
            file('app/src/main/java/club/device/adb/AdbBridge.kt'),
            file('app/src/main/java/club/device/adb/Shell.kt'),
          ]),
          file('app/src/main/java/club/device/MainActivity.kt'),
        ]),
        file('app/src/main/AndroidManifest.xml'),
      ]),
      dir('app/src/test', [file('app/src/test/LoginManagerTest.kt')]),
    ]),
    file('app/build.gradle.kts'),
  ]),
  dir('fuzz', [file('fuzz/harness.c'), file('fuzz/corpora.txt')]),
  dir('docs', [file('docs/spec-wa-login.md'), file('docs/plan-v2.md')]),
  file('settings.gradle.kts'),
  file('README.md'),
];

export const clubWorktrees: Worktree[] = [
  {
    id: 'main',
    projectId: 'club-device',
    branch: 'main',
    path: '/work/club-device',
    agent: null,
    machine: null,
  },
  {
    id: 'wa-login-classes',
    projectId: 'club-device',
    branch: 'feature/wa-login-classes',
    path: '/work/.worktrees/club-device/wa-login-classes',
    agent: 'Tony',
    machine: 'devbox',
  },
  {
    id: 'wa-login-build',
    projectId: 'club-device',
    branch: 'feature/wa-login',
    path: '/work/.worktrees/club-device/wa-login',
    agent: 'Mark',
    machine: 'build-box',
  },
  {
    id: 'fuzz-adb',
    projectId: 'club-device',
    branch: 'bugfix/fuzz-adb-bridge',
    path: '/work/.worktrees/club-device/fuzz-adb',
    agent: 'Leo',
    machine: 'build-box',
  },
];

export const clubStateMachines: StateMachine[] = [
  {
    id: 'wa-link',
    projectId: 'club-device',
    name: 'WA link',
    file: 'app/src/main/java/club/device/login/LinkState.kt',
    states: ['idle', 'linking', 'linked', 'expired'],
    transitions: [
      { from: 'idle', to: 'linking', on: 'scan QR' },
      { from: 'linking', to: 'linked', on: 'session token' },
      { from: 'linking', to: 'idle', on: 'timeout' },
      { from: 'linked', to: 'expired', on: 'token revoked' },
      { from: 'expired', to: 'linking', on: 'scan QR' },
    ],
  },
  {
    id: 'adb-bridge',
    projectId: 'club-device',
    name: 'adb bridge',
    file: 'app/src/main/java/club/device/adb/AdbBridge.kt',
    states: ['offline', 'connecting', 'online'],
    transitions: [
      { from: 'offline', to: 'connecting', on: 'device found' },
      { from: 'connecting', to: 'online', on: 'auth ok' },
      { from: 'online', to: 'offline', on: 'unplugged' },
    ],
  },
];
