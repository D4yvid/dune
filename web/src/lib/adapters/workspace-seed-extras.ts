import { clubSources, lineOf } from './source-files.ts';
import type {
  AgentLimit,
  CodeSymbol,
  DocEntry,
  Skill,
  SymbolKind,
  ViewEntry,
} from './workspace.ts';

/** club-device's docs, views, skills and codegraph symbols (v9 sidebar). */

const plan = `# Plan v2: WA login flow

Users log in once and the device stays linked.

## Work items

1. Store session tokens in the Android Keystore (CTO).
2. Map \`LoginManager\` and \`TokenStore\` (Tony, done).
3. Link flow in the app (Mark, Leo, Owen, Hugo).
4. Pentest the link flow after merge-ready (Pentest ×4).

## Estimate

About 2 days. Improver notes: 2.
`;

/** The log book in its fixed format (see project/logbook.ts). */
const logbook = `# Log book

## 2026-12-24
- 16:45 · Leo · fuzz · Started 12 corpora on build-box.
- 16:41 · Mark · build · Prepared the worktree for the WA login flow.
- 16:40 · Pearl · plan · Plan v2 ready for the owner, with the Keystore change.
- 16:38 · Saul · review · Plan v2 ok after the Keystore change; improver left 2 notes.
- 16:30 · Tony · rename · Renamed the login classes in the graph (31 refs).
- 16:24 · CTO · risk · Session tokens stored on disk in clear: needs Android Keystore.
- 16:21 · Pearl · task · New task from the owner: WA login flow.
- 09:02 · Pearl · standup · Two threads open: WA login flow and fuzz adb bridge.

## 2026-12-23
- 18:10 · Leo · fuzz · Harness compiles against the adb bridge.
- 14:50 · Tony · design · Drew the link states: idle, linking, linked, expired.
- 11:04 · Pearl · spec · Wrote the spec for the WA login.

## 2026-12-20
- 09:15 · Pearl · start · Started the log book.
`;

export const clubDocs: DocEntry[] = [
  {
    id: 'plan-v2',
    projectId: 'club-device',
    title: 'plan v2: WA login',
    icon: 'file-text',
    markdown: plan,
    approval: 'club-m6',
    folder: 'plans',
  },
  {
    id: 'spec-wa-login',
    projectId: 'club-device',
    title: 'spec: WA login',
    icon: 'file-text',
    markdown: '# Spec: WA login\n\n- One login per device.\n- Tokens never on disk in clear.\n',
    approval: null,
    folder: 'specs',
  },
  {
    id: 'logbook',
    projectId: 'club-device',
    title: 'Log book',
    icon: 'notebook',
    markdown: logbook,
    approval: null,
    folder: null,
    kind: 'logbook',
  },
];

const page = (body: string) =>
  `<!doctype html><html><body style="margin:0;background:#282828;color:#ddc7a1;font:14px monospace;display:grid;place-items:center;height:100vh">${body}</body></html>`;

export const clubViews: ViewEntry[] = [
  {
    id: 'device-live',
    projectId: 'club-device',
    title: 'device live',
    icon: 'smartphone',
    html: page('<p>device stream · connected</p>'),
    options: [
      { id: 'touches', label: 'Show touches', kind: 'toggle', value: true },
      {
        id: 'refresh',
        label: 'Refresh',
        kind: 'select',
        choices: ['live', '5s', 'paused'],
        value: 'live',
      },
    ],
  },
  {
    id: 'test-board',
    projectId: 'club-device',
    title: 'test board',
    icon: 'test-tube',
    html: page('<p>412 passed · 3 running</p>'),
    options: [
      { id: 'failed-only', label: 'Failed only', kind: 'toggle', value: false },
      {
        id: 'group',
        label: 'Group by',
        kind: 'select',
        choices: ['suite', 'file', 'agent'],
        value: 'suite',
      },
    ],
  },
  {
    id: 'design-login',
    projectId: 'club-device',
    title: 'design: login',
    icon: 'colors-swatch',
    html: page('<p>login screen draft</p>'),
    options: [{ id: 'dark', label: 'Dark theme', kind: 'toggle', value: true }],
  },
];

export const clubSkills: Skill[] = [
  { name: 'tdd', scope: 'global', description: 'Write the failing test first' },
  { name: 'code-review', scope: 'global', description: 'Review a diff before merge' },
  { name: 'pentest', scope: 'global', description: 'Attack the change like an outsider' },
  {
    name: 'reverse-engineering',
    scope: 'project',
    description: 'radare2 and the codegraph on the APK',
  },
  { name: 'android-keystore', scope: 'project', description: 'Store secrets in the Keystore' },
  { name: 'adb-bridge', scope: 'project', description: 'Drive the device over adb' },
  { name: 'release-notes', scope: 'global', description: 'Write notes from merged work' },
];

const D = 'app/src/main/java/club/device';
const LM = `${D}/login/LoginManager.kt`;
const TS = `${D}/login/TokenStore.kt`;
const LS = `${D}/login/LinkState.kt`;
const PH = `${D}/login/Phones.kt`;
const DL = `${D}/DeviceLink.kt`;
const AB = `${D}/adb/AdbBridge.kt`;
const ADB = `${D}/adb/Adb.kt`;
const MA = `${D}/MainActivity.kt`;

/** A symbol at the first line of its file that holds `needle`. */
const sym = (
  name: string,
  kind: SymbolKind,
  file: string,
  needle: string,
  signature?: string,
): CodeSymbol => ({
  name,
  kind,
  file,
  line: lineOf(clubSources, file, needle),
  ...(signature ? { signature } : {}),
});

export const clubSymbols: CodeSymbol[] = [
  sym('LoginManager', 'class', LM, 'class LoginManager'),
  sym('LoginManager.TIMEOUT_MS', 'constant', LM, 'TIMEOUT_MS =', 'TIMEOUT_MS = 60_000'),
  sym('LoginManager.store', 'field', LM, 'val store', 'store: TokenStore'),
  sym('LoginManager.start', 'method', LM, 'fun start', 'start(phone: String): Boolean'),
  sym('LoginManager.link', 'method', LM, 'fun link', 'link(code: String): LinkState'),
  sym('LoginManager.cancel', 'method', LM, 'fun cancel', 'cancel()'),
  sym('TokenStore', 'class', TS, 'class TokenStore'),
  sym('TokenStore.token', 'field', TS, 'var token', 'token: String?'),
  sym('TokenStore.save', 'method', TS, 'fun save', 'save(token: String)'),
  sym('TokenStore.load', 'method', TS, 'fun load', 'load(): String?'),
  sym('LinkState', 'enum', LS, 'enum class'),
  sym('LinkState.IDLE', 'enum_case', LS, 'IDLE'),
  sym('LinkState.LINKING', 'enum_case', LS, 'LINKING'),
  sym('LinkState.LINKED', 'enum_case', LS, 'LINKED'),
  sym('LinkState.EXPIRED', 'enum_case', LS, 'EXPIRED'),
  sym('Session', 'struct', LS, 'class Session'),
  sym('Session.phone', 'field', LS, 'val phone', 'phone: String'),
  sym('Session.expiresAt', 'field', LS, 'val expiresAt', 'expiresAt: Long'),
  sym('Linkable', 'interface', DL, 'interface Linkable'),
  sym('Linkable.pair', 'method', DL, 'fun pair', 'pair(device: Device): Boolean'),
  sym('DeviceLink', 'class', DL, 'class DeviceLink'),
  sym('DeviceLink.pair', 'method', DL, 'override fun pair', 'pair(device: Device): Boolean'),
  sym('AdbBridge', 'class', AB, 'class AdbBridge'),
  sym('AdbBridge.send', 'method', AB, 'fun send', 'send(cmd: String): Result'),
  {
    ...sym('connectAll', 'function', AB, 'fun connectAll', 'connectAll(hosts: List<String>)'),
    namespace: 'club.tools.adb',
  },
  {
    ...sym('formatPhone', 'function', PH, 'fun formatPhone', 'formatPhone(raw: String): String'),
    namespace: 'club.login',
  },
  {
    ...sym('MAX_DIGITS', 'constant', PH, 'MAX_DIGITS =', 'MAX_DIGITS = 15'),
    namespace: 'club.login',
  },
  sym('Adb', 'module', ADB, 'package'),
  sym('Adb.DEFAULT_PORT', 'constant', ADB, 'DEFAULT_PORT =', 'DEFAULT_PORT = 5037'),
  sym('Adb.devices', 'function', ADB, 'fun devices', 'devices(): List<Device>'),
  sym('MainActivity', 'class', MA, 'class MainActivity'),
  sym('MainActivity.onCreate', 'method', MA, 'fun onCreate', 'onCreate(state: Bundle?)'),
];

const HOUR = 3_600_000;

/** Invented use until the daemon reads each engine's real limits. */
export const seedLimits = (now: number): AgentLimit[] => [
  {
    engine: 'claude-code',
    session: { pct: 42, resetsAt: now + 2 * HOUR },
    week: { pct: 18, resetsAt: now + 72 * HOUR },
  },
  {
    engine: 'codex',
    session: { pct: 7, resetsAt: now + 4 * HOUR },
    week: { pct: 31, resetsAt: now + 120 * HOUR },
  },
  {
    engine: 'antigravity',
    session: { pct: 88, resetsAt: now + HOUR / 2 },
    week: { pct: 64, resetsAt: now + 48 * HOUR },
  },
];
