import type { FileNode, Worktree } from './workspace.ts';

/** club-device's checkout and the worktrees its agents work in (invented). */

const file = (path: string): FileNode => ({ name: path.split('/').at(-1) ?? path, path });
const dir = (path: string, children: FileNode[]): FileNode => ({
  name: path.split('/').at(-1) ?? path,
  path,
  children,
});

const D = 'app/src/main/java/club';
const kids = (folder: string, names: string[]) => names.map((n) => file(`${folder}/${n}`));

export const clubFiles: FileNode[] = [
  dir('app', [
    dir('app/src', [
      dir('app/src/main', [
        dir(`${D}/chat`, kids(`${D}/chat`, ['Outbox.kt', 'WhatsappMessage.kt'])),
        dir(`${D}/device`, [
          dir(
            `${D}/device/login`,
            kids(`${D}/device/login`, [
              'DeviceLogin.kt',
              'LinkState.kt',
              'LoginManager.kt',
              'Phones.kt',
              'TokenStore.kt',
            ]),
          ),
          dir(
            `${D}/device/adb`,
            kids(`${D}/device/adb`, ['Adb.kt', 'AdbBridge.kt', 'BridgeState.kt', 'Shell.kt']),
          ),
          ...kids(`${D}/device`, ['DeviceLink.kt', 'MainActivity.kt']),
        ]),
        file('app/src/main/AndroidManifest.xml'),
      ]),
      dir('app/src/test', [file('app/src/test/LoginManagerTest.kt')]),
    ]),
    file('app/build.gradle.kts'),
  ]),
  dir('fuzz', [file('fuzz/harness.c'), file('fuzz/corpora.txt')]),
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
