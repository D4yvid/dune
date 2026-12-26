# Usable Skeleton Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The owner holds 1:1 conversations with real Claude and Codex agents from the PWA, served by the daemon on the devbox behind a real domain with TLS.

**Architecture:**
- **The daemon serves the built PWA** from a folder (`--web-dir`), with cache headers that suit hashed assets and the service worker, an SPA fallback that never answers a missing script with HTML, compression, and a static-file bucket of its own. It also answers `GET /v1/auth/session`, so the PWA can tell a revoked device from a dropped network.
- **The PWA gains a live transport** under `web/src/lib/adapters/live/`:
  - one WebSocket with the hello, command correlation, resume and resync of the wire, plus the binary stream frames;
  - the connection status;
  - the `loads` loaders.

  The `auth` and `conversations` adapters go live on it. Every other adapter stays local, behind the build switch `VITE_DUNE_ADAPTER=live`.
- **The Docker image builds the PWA** and the daemon serves it. A recipe puts Caddy with automatic HTTPS in front of it.

This is the A2 block of `docs/ROADMAP.md`. It runs after plan 3 (`2026-12-25-agent-services.md`) Task 11, before plan 3 goes on with Task 12. Plan 6 (`2026-12-27-frontend-integration.md`) makes every other adapter live.

**Tech Stack:** what plan 3 uses, plus:
- `tower-http` with the features `fs`, `compression-br`, `compression-gzip` and `set-header`;
- in `web/`: TypeScript, Svelte 5 runes, Vitest with fake timers, and `bun`;
- `oven/bun`, pinned by digest, as the image's web build stage;
- Caddy on the devbox host (documented, not shipped).

**Spec:** `docs/superpowers/specs/2026-12-27-frontend-integration-design.md`:
- §1, how a live adapter works;
- §4, A2;
- §7, the ownership of `web/` and the notes;
- §8, deploy;
- §9, conflicts 1–3.

Also:
- `docs/ROADMAP.md` §1 (the A2 row) and §3;
- DESIGN §20, §21 and §25.1;
- plan 2 (`2026-12-25-agents.md`) Task 15 Step 7, with the items carried over from the PR #4 body;
- the PWA on `feature/frontend`: `web/src/lib/adapters/{index.ts,auth.ts,conversations.ts,loads.svelte.ts,app-error.ts,connection.svelte.ts,guard.ts}` and `web/src/lib/home/start.ts`.

## Global Constraints

- English only: code, identifiers, comments, docs, commit messages, file and folder names.
- License AGPL-3.0-only (`license = "AGPL-3.0-only"` in every crate).
- Conventional Commits (`feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`, `ci:`, `perf:`, `build:`, optional scope, several separated by commas). `scripts/check-commits.sh` enforces it.
- **GitFlow** *(plan call, spec §9.2)*:
  - work on `feature/usable-skeleton`, branched from `feature/agent-services` at plan 3 Task 11's commit;
  - Task 2 merges `origin/feature/frontend` into it;
  - merge into `master` by pull request only, with the owner's permission, after plan 3's and the frontend's pull requests;
  - never commit to `main` or `master`.
- Every source file ≤ 300 lines (`scripts/check-file-length.sh` covers `.rs`, `.ts`, `.svelte` and `.sh`). Function cognitive complexity ≤ 15. New behaviour goes into new files, named in each task.
- Rust:
  - no `unwrap()`/`expect()` outside tests;
  - no `as` casts;
  - no `unsafe`;
  - a blank line before `return`, before and after `if` blocks, and after multi-line `let` statements.
- **Daemon settings.** New settings go into `ServiceConfig` (plan 3 Task 11); limits go into `Limits` and `LimitArgs`. No `ServerConfig { … }` literal changes.
- **Wire.** A2 adds no command, reply or event. The new HTTP route answers JSON with the existing `ErrorCode`s. Envelope `v = 1`, `PROTOCOL_MIN = 1`, `PROTOCOL_MAX = 1`.
- **`web/` belongs to the frontend track** *(ruling)*. This plan may create and change only:
  - `web/src/lib/adapters/**`;
  - `web/vitest.e2e.config.ts`.

  Never edit a component (`.svelte`), a route, `vite.config.ts`, `package.json` or any other module. When a screen lacks a state the live data needs, add a note to `docs/frontend/integration-notes.md` (spec §7) instead.
- **Web TDD** *(ruling)*. The frontend track's "TDD paused" covers its own UI work. The live adapters are new code that talks to the daemon, so each behaviour starts with a failing Vitest test against the fake socket (`live/fake-socket.ts`). The existing web suite stays green.
- **TypeScript** follows the frontend's lint and format (`bun run lint`, `bun run format:check`), its architecture rules (`bun run arch`) and `knip` (`bun run dead`). No `any`; no non-null `!` where a check fits.
- TDD on the Rust side too: every behaviour starts with a failing test. The report shows the RED run.
- **Never write the devbox host name or the domain** into committed files. Use `<devbox>` and `<domain>`. The Docker smoke runs against `DOCKER_HOST=ssh://<devbox>` as the `dune-smoke` compose project only, through `scripts/smoke-docker.sh`.
- **The clipboard.** After editing DESIGN.md, run `timeout 5 wl-copy < docs/DESIGN.md || true` *(plan call: the owner wants it copied, and a bare `wl-copy` hangs where no Wayland seat exists)*.
- `scripts/verify.sh` passes before every commit; it runs the web gate (`bun run verify`) too. Commit only your own paths (`git commit -- <paths>`).

## Review Focus

1. **A stale cache serving the wrong bytes.** Cases:
   - a browser or proxy holding yesterday's `index.html`;
   - a service worker asking for a hashed chunk that a new build removed.

   Expected: `index.html` and the fallback are `no-cache`; a missing `/_app/immutable/x.js` is a 404, never `index.html` with status 200. Task 1: `a_missing_asset_is_a_404_not_the_page`.
2. **The connection dropping mid-turn.** Cases:
   - the phone sleeps and wakes;
   - the daemon restarts while an agent answers;
   - the ring overflows while away.

   Expected: the answer continues after the reconnect with no item lost or doubled; an overflow resyncs and reloads the open conversation; a send in flight at the drop rejects with `unreachable` and the draft comes back. Task 2: `resumes_from_the_last_seq_after_a_drop`, `a_resync_reloads_the_open_conversation`, `commands_in_flight_when_the_socket_drops_reject_unreachable`.
3. **A device that is no longer signed in.** The device is revoked from another one, or its cookie is gone. Expected: no endless reconnect loop; the transport checks the session, clears the marker and goes to `/login`. Task 1: `the_session_check_is_401_for_a_revoked_device`. Task 2: `two_failed_connects_check_the_session_and_a_401_signs_out`.
4. **A proxy that is set up wrong.** The origin is missing from `DUNE_ALLOWED_ORIGINS`, or the proxy drops the upgrade headers. Expected: the smoke and the recipe's own check name the cause (`403` from the WebSocket upgrade with the domain's origin) instead of a silent "offline". Task 3: the smoke's origin check and the recipe's `curl` check.
5. **A first message that cannot start a session.** There is no profile for the engine, or the daemon is down. Expected: the provisional conversation stays, with the owner's message and an error line in words, and the next send tries the start again. Nothing is lost. Task 2: `a_failed_start_shows_the_reason_and_the_next_send_retries`.

---

### Task 1: The daemon serves the PWA and answers the session check

**Files:**
- Create:
  - `crates/dune-daemon/src/server/web.rs`: the static service and its fallback;
  - `crates/dune-daemon/src/server/web_policy.rs`: pure cache and fallback rules;
  - `crates/dune-daemon/src/server/whoami.rs`: `GET /v1/auth/session`.
- Modify:
  - `crates/dune-daemon/Cargo.toml` (`tower-http`);
  - `crates/dune-daemon/src/server/mod.rs` (the routes, `mod web; mod web_policy; mod whoami;`);
  - `crates/dune-daemon/src/server/state.rs` (`AppState::static_buckets`);
  - `crates/dune-daemon/src/server/limits.rs`: a path outside `/v1/` takes a token from the static bucket;
  - `crates/dune-daemon/src/config.rs` (`ServiceConfig::web_dir`);
  - `crates/dune-daemon/src/cli/serve.rs` (`--web-dir`);
  - `crates/dune-daemon/src/limits/mod.rs` (`Limits::static_files`);
  - `crates/dune-daemon/src/cli/limits.rs` (`--static-rate-burst`, `--static-rate-per-sec`).
- Test: `crates/dune-daemon/tests/web.rs`, `crates/dune-daemon/tests/auth.rs`, and `crates/dune-daemon/src/server/web_policy.rs` (unit tests)

**Interfaces:**
- Consumes: plan 3 Task 11's `ServiceConfig` and `server/state.rs`.
- Produces:
  - `ServiceConfig::web_dir: Option<PathBuf>`, from `--web-dir` (env `DUNE_WEB_DIR`).
  - `Limits::static_files: Rate`, from `--static-rate-burst` (env `DUNE_STATIC_RATE_BURST`, default 600) and `--static-rate-per-sec` (env `DUNE_STATIC_RATE_PER_SEC`, default 100).
  - `web_policy`:
    - `cache_control(path: &str) -> &'static str`:
      - `/_app/immutable/` → `public, max-age=31536000, immutable`;
      - `/`, `/index.html`, `/service-worker.js`, `/manifest.webmanifest`, `/_app/version.json` → `no-cache`;
      - else `public, max-age=3600`;
    - `falls_back(path: &str) -> bool`: true when the last segment has no `.`, so a missing extensionless path answers `index.html`.
  - `web::routes(dir: &Path) -> Router<SharedState>`, built from:
    - `ServeDir` with `precompressed_br()` and `precompressed_gzip()`;
    - a fallback that serves `index.html` (`no-cache`) when `falls_back`, else 404;
    - `CompressionLayer` (br, gzip);
    - `SetResponseHeader`s: `Cache-Control` from `cache_control`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: same-origin`, `X-Frame-Options: DENY`.

    `server::router` mounts it as the fallback service when `web_dir` is set.
  - `/v1/{*rest}` with no route answers `404 {"code":"not_available"}`. Without `web_dir`, any other path is a plain 404.
  - `GET /v1/auth/session` takes the token like `/v1/ws` (Bearer or the `dune_device` cookie):
    - a valid token → `200 {"device_id":…,"device_name":…}`;
    - none, unknown or revoked → `401 {"code":"unauthorized"}`;
    - an unknown token counts in `token_failures`, as in `ws::check_token`. Share that function instead of copying it, so jscpd stays clean.

- [ ] **Step 1: Write the failing tests.**
  - `web_policy.rs` unit tests:
    - `immutable_assets_cache_for_a_year`;
    - `the_shell_and_the_worker_are_never_cached` (each of the five paths);
    - `other_files_cache_for_an_hour`;
    - `only_extensionless_paths_fall_back` (`/p/club/docs` → true; `/_app/immutable/a.js` and `/favicon.png` → false).
  - `tests/web.rs`: a test server with `web_dir` set to a temp folder holding `index.html` (2 KiB of text), `_app/immutable/a.js`, `service-worker.js` and `favicon.png`:
    - `the_root_serves_index_html_with_no_cache`;
    - `immutable_assets_are_cached_for_a_year`;
    - `the_service_worker_is_never_cached`;
    - `an_app_path_falls_back_to_index_html` (`/p/club/docs` → 200, `text/html`, `no-cache`);
    - `a_missing_asset_is_a_404_not_the_page` (`/_app/immutable/gone.js` → 404);
    - `an_unknown_v1_path_is_a_json_404`;
    - `path_traversal_stays_inside_the_web_dir` (`/../dune.db` and `/%2e%2e/dune.db` → 404, with a `dune.db` file next to the web dir);
    - `responses_are_compressed_when_asked` (`Accept-Encoding: br` → `content-encoding: br` on `index.html`);
    - `static_responses_carry_the_safety_headers`;
    - `static_files_use_their_own_bucket`: with `http` burst 1 and `static_files` burst 50, ten asset requests all succeed and a second `/v1/auth/session` is `429`;
    - `without_a_web_dir_the_root_is_404`.
  - `tests/auth.rs`:
    - `the_session_check_answers_the_device_for_a_valid_cookie` (log in, send the cookie, get the device id and name);
    - `the_session_check_is_401_without_a_token`;
    - `the_session_check_is_401_for_a_revoked_device` (`device.revoke` from a second device first);
    - `unknown_tokens_on_the_session_check_count_as_failures` (with `ws_token_failures` max 2, the third try is `429`).

  Run: `cargo nextest run -p dune-daemon --test web --test auth && cargo nextest run -p dune-daemon web_policy`. Expected: FAIL (no route, no setting).
- [ ] **Step 2: Implement it** with the interfaces above. Add the two `LimitArgs` to `cli/limits.rs`'s env-name table test.
- [ ] **Step 3: Run the tests.** Same command. Expected: PASS.
- [ ] **Step 4: Run the gate.** Run `scripts/verify.sh`. Expected: exit 0.
- [ ] **Step 5: Commit.** `git commit -m "feat(daemon): serve the PWA and answer the session check" -- crates/dune-daemon Cargo.lock`

### Task 2: The live transport and real conversations in the PWA

**Files:**
- Merge first: `origin/feature/frontend` (Step 1).
- Create, all under `web/src/lib/adapters/live/`:
  - `frames.ts`: binary stream frames;
  - `backoff.ts`: retry delays;
  - `socket.ts`: the WebSocket seam and the URL;
  - `pending.ts`: commands waiting for their reply;
  - `transport.svelte.ts`: the client and its status;
  - `session-check.ts`;
  - `errors.ts`;
  - `cache.svelte.ts`: keyed reactive caches;
  - `profiles.ts`: the engine's profile;
  - `aliases.ts`: provisional conversation ids;
  - `conversation-map.ts`: session and transcript to the PWA's types;
  - `conversations.svelte.ts`;
  - `session.ts`: auth tied to the transport;
  - `index.ts`: `startLive`;
  - `fake-socket.ts`: the test double.
- Create: `docs/frontend/integration-notes.md`
- Modify: `web/src/lib/adapters/index.ts`
- Test, under `web/src/lib/adapters/live/`: `frames.test.ts`, `backoff.test.ts`, `transport.test.ts`, `transport-reconnect.test.ts`, `session-check.test.ts`, `conversation-map.test.ts`, `conversations.test.ts`, `conversations-send.test.ts`

**Interfaces:**
- Consumes: the generated types in `web/src/lib/proto/` (`Command`, `Reply`, `Event`, `Envelope`, `Hello`, `Welcome`, `ErrorData`, `Session`, `SessionItem`, `EngineProfile`); `LoadRegistry`, `AppError`, `appError`, `ConnectionStatus`, `LocalStore`, `newId`, the PWA's `ConversationsAdapter`, `Conversation`, `ChatMessage` and `AuthAdapter`; Task 1's `GET /v1/auth/session`.
- Produces:
  - `frames.ts`: `type StreamFrame = { stream: number; seq: number; payload: Uint8Array }`, `encodeStreamFrame(frame: StreamFrame): Uint8Array`, `decodeStreamFrame(data: ArrayBuffer): StreamFrame | null` (`null` when shorter than 9 bytes or the first byte is not `0x02`).
  - `backoff.ts`: `retryDelay(attempt: number, random: () => number): number`. The base is `[500, 1000, 2000, 4000, 8000]` ms by attempt, then 15 000, times `0.8 + 0.4 * random()`.
  - `socket.ts`: `type WebSocketLike` (the subset used: `send`, `close`, `readyState`, `binaryType`, `onopen`, `onmessage`, `onclose`, `onerror`), `browserSocket(url: string): WebSocketLike` and `socketUrl(location: { protocol: string; host: string }): string` (`wss://<host>/v1/ws` for `https:`, else `ws://`).
  - `errors.ts`: `fromErrorData(data: ErrorData): AppError` (code and message as they are), `UNREACHABLE = appError('unreachable', 'dune is not reachable.')`, `TIMED_OUT = appError('failed', 'dune did not answer in time.')`.
  - `session-check.ts`: `type SessionCheck = 'ok' | 'signed_out' | 'unreachable'`, `checkSession(fetchFn: typeof fetch): Promise<SessionCheck>`: 200 → `ok`, 401 → `signed_out`, anything else or a throw → `unreachable`.
  - `transport.svelte.ts`:
    ```ts
    export type TransportOptions = {
      url: string;
      client: string; // `dune-web/${__DUNE_VERSION__}`
      connect: (url: string) => WebSocketLike;
      checkSession: () => Promise<SessionCheck>;
      onSignedOut: () => void;
      now?: () => number;
      random?: () => number;
      isOnline?: () => boolean;
    };
    export type Transport = Connection & {
      start(): void;
      stop(): void;
      send(command: Command): Promise<Reply>;
      subscribe(listener: (event: Event) => void): () => void;
      onResync(listener: () => void): () => void;
      onStream(stream: number, handler: (frame: StreamFrame) => void): () => void;
      sendStream(stream: number, payload: Uint8Array): void;
    };
    export function createTransport(options: TransportOptions): Transport;
    ```
    The rules are spec §1:
    - command ids `c1`, `c2`, …;
    - `SEND_WAIT_MS = 10_000`, `REPLY_TIMEOUT_MS = 60_000`, `OFFLINE_AFTER_MS = 60_000`;
    - the browser's `online` and `visibilitychange` events, when `window` exists;
    - an unknown event `type` goes to the listeners like any other and harms nothing.

    `pending.ts` holds the id → resolver map with its timers, so the transport file stays small.
  - `cache.svelte.ts`: `type KeyedCache<T> = { get(key: string): T | undefined; set(key: string, value: T): void; delete(key: string): void; clear(): void; subscribe(listener: () => void): () => void }` and `keyedCache<T>(): KeyedCache<T>`, over a `SvelteMap` with raw values. `set` and `delete` notify the listeners.
  - `profiles.ts`: `profileFor(transport: Transport, engine: string): Promise<string>`. It picks the oldest `engine.profile.list` entry whose `engine` matches. It caches the list for the transport's life and reloads it on a resync. With none, it rejects with `appError('not_available', 'No <name> profile yet. Create one with dune client (docs/install/devbox.md).')`, where `<name>` is `Claude Code`, `Codex`, `Antigravity`, or the id as given.
  - `aliases.ts`: `aliasStore(store: LocalStore): { resolve(id: string): string; set(provisional: string, sessionId: string): void }`, under the local-store key `dune.conversation-aliases`.
  - `conversation-map.ts`:
    - `conversationOf(session: Session): Conversation`: `{ id, title, agent: session.engine, createdAt: session.created_at }`;
    - `chatMessagesOf(session: Session, items: SessionItem[]): ChatMessage[]`, by the rules of spec §4.
  - `conversations.svelte.ts`: `liveConversations(deps: { transport: Transport; loads: LoadRegistry; store: LocalStore; now?: () => number }): ConversationsAdapter`:
    - it registers the loaders `conversations` (`session.list {project_id: null}`) and `conversation` (`session.transcript` in pages of 500 until `from + items.length === total`);
    - it follows `session.updated`, `session.item` and `session.deleted`;
    - on a resync it clears its caches.
  - `session.ts`: `liveSession(auth: AuthAdapter, transport: Transport): AuthAdapter`. Login starts the transport once the login succeeds; `signOut` stops it, then signs out.
  - `index.ts`: `startLive(deps: { store: LocalStore; device: string; loads: LoadRegistry; fetchFn: typeof fetch }): { transport: Transport; auth: AuthAdapter; conversations: ConversationsAdapter }`.
    - `onSignedOut` runs `auth.signOut()`, then `location.replace('/login')`.
    - The transport starts at once when `auth.signedIn()`.
  - `adapters/index.ts`: with `mode === 'live'`, `connection`, `auth` and `conversations` come from `startLive`. Every other export is unchanged. In live mode `whenFaultsChange` still resets `loads`, which is harmless.
  - `fake-socket.ts`: `class FakeSocket implements WebSocketLike` with:
    - `sent: string[]` and `sentBinary: Uint8Array[]`;
    - `open()`;
    - `receive(json: unknown)` and `receiveBinary(bytes: Uint8Array)`;
    - `drop(code = 1006, reason = '')`;

    plus `fakeConnect(): { connect: (url: string) => WebSocketLike; sockets: FakeSocket[] }`.

- [ ] **Step 1: Bring the PWA in.** Check that the frontend track has pushed the states sweep: `git ls-tree --name-only origin/feature/frontend web/src/lib/adapters/loads.svelte.ts` prints the path. If it does not, the task is blocked: report it and stop here, since the adapters below are written against that shape.

  Run `git merge --no-ff origin/feature/frontend`. Resolve `web/src/lib/proto/` by regenerating it (`cargo nextest run -p dune-proto`), since this branch's types are newer. Resolve `docs/DESIGN.md` by keeping both sides' sections.

  Run `scripts/verify.sh`. Expected: exit 0. Commit the merge (`git commit --no-edit`).
- [ ] **Step 2: Write the failing transport tests** (Vitest, fake timers, `fakeConnect`):
  - `frames.test.ts`:
    - `a_frame_round_trips` (stream `0x01020304`, seq 7, payload `[9, 8]` → bytes `02 01 02 03 04 00 00 00 07 09 08`);
    - `a_short_or_foreign_frame_decodes_to_null`.
  - `backoff.test.ts`: `delays_double_up_to_15_s_with_jitter` (with `random` 0 and 1: 400/600, …, 12 000/18 000).
  - `session-check.test.ts`: `200_is_ok_401_is_signed_out_and_a_throw_is_unreachable`.
  - `transport.test.ts`:
    - `sends_hello_with_protocol_1_and_no_resume_on_the_first_connect` (`{type:'hello', protocol:1, client:'dune-web/test', resume_from:null, resume_run:null}`);
    - `goes_online_after_the_welcome`;
    - `correlates_results_by_command_id` (two sends, replies in reverse order);
    - `rejects_an_error_frame_as_the_daemons_app_error` (`{code:'conflict', message:'taken'}` → that `AppError`);
    - `a_command_without_an_answer_in_60_s_rejects_failed`;
    - `binary_frames_reach_their_stream_handler` and `send_stream_writes_the_header`;
    - `unknown_event_types_reach_listeners_and_break_nothing`.
  - `transport-reconnect.test.ts`:
    - `resumes_from_the_last_seq_after_a_drop` (after events with seq 4 and 9 and run `r1`, the next hello carries `resume_from: 9, resume_run: 'r1'`);
    - `direct_events_do_not_move_the_resume_point` (seq 0);
    - `a_resync_event_calls_the_resync_listeners`;
    - `a_new_run_id_after_a_reconnect_counts_as_a_resync`;
    - `commands_in_flight_when_the_socket_drops_reject_unreachable`;
    - `a_command_sent_while_reconnecting_waits_then_rejects_after_10_s`;
    - `a_command_sent_while_reconnecting_goes_out_once_online`;
    - `status_is_reconnecting_then_offline_after_60_s_of_failures`;
    - `the_browser_going_online_retries_at_once`;
    - `two_failed_connects_check_the_session_and_a_401_signs_out` (`onSignedOut` called once; no further sockets);
    - `close_1008_checks_the_session`;
    - `stop_closes_and_never_reconnects`.

  Run: `cd web && bunx vitest run src/lib/adapters/live`. Expected: FAIL (modules missing).
- [ ] **Step 3: Implement** `frames.ts`, `backoff.ts`, `socket.ts`, `errors.ts`, `session-check.ts`, `pending.ts`, `transport.svelte.ts` and `fake-socket.ts`. Run the same command. Expected: the transport tests PASS.
- [ ] **Step 4: Write the failing conversation tests.**
  - `conversation-map.test.ts`:
    - `user_and_agent_items_become_owner_and_agent_messages`;
    - `an_agent_message_takes_the_time_of_the_user_item_before_it`;
    - `error_and_permission_items_become_agent_lines` (`**Error:** boom`, `**Waiting for permission:** Write file`);
    - `thought_tool_plan_and_turn_end_items_are_not_shown`;
    - `message_ids_are_session_and_index`.
  - `conversations.test.ts`:
    - `lists_only_projectless_sessions_newest_first`;
    - `the_conversation_key_loads_the_whole_transcript_in_pages_of_500` (`total` 1 200 → three `session.transcript` sends with `from` 0, 500 and 1 000);
    - `session_item_events_update_the_messages_live` (an existing index replaces its message);
    - `a_deleted_session_leaves_the_list`;
    - `a_resync_reloads_the_open_conversation`;
    - `subscribers_hear_every_change`.
  - `conversations-send.test.ts`:
    - `create_returns_a_conversation_at_once_and_send_starts_the_session`: `session.start` with the oldest profile of `claude-code`, `project_id: null`, the title cut to 60 characters, and the body as the prompt;
    - `the_provisional_id_keeps_working_after_the_start` (`get` and `messages` of `new-…` answer the session's, and a new adapter on the same store still resolves it);
    - `send_on_an_idle_session_prompts_and_resolves_when_the_turn_ends`;
    - `send_on_a_working_session_steers`;
    - `send_rejects_with_the_daemons_error`;
    - `no_profile_for_the_engine_rejects_not_available_with_words`;
    - `a_failed_start_shows_the_reason_and_the_next_send_retries`.

  Run: `cd web && bunx vitest run src/lib/adapters/live`. Expected: FAIL.
- [ ] **Step 5: Implement** `cache.svelte.ts`, `profiles.ts`, `aliases.ts`, `conversation-map.ts`, `conversations.svelte.ts`, `session.ts` and `index.ts`, then switch `adapters/index.ts`. Run the same command. Expected: PASS.
- [ ] **Step 6: File the frontend notes.** Create `docs/frontend/integration-notes.md`, with a heading per note (date, screen, what is missing, what the adapter does meanwhile):
  - the conversation view shows a permission request and a session error only as agent lines; it needs states of its own, and a way to answer a permission request (`permission.answer`);
  - `home/start.ts` ignores the rejection of the first `send` (`void conversations.send(...)`), so a failed start shows only in the conversation; the start screen could show it.
- [ ] **Step 7: Run the gate.** Run `scripts/verify.sh`. Expected: exit 0, with `bun run verify` (lint, format, arch, knip, check, test, build) green.
- [ ] **Step 8: Commit.** `git commit -m "feat(web): live transport, auth and conversations on the daemon" -- web/src/lib/adapters docs/frontend/integration-notes.md`

### Task 3: The image serves the PWA, a real-daemon check, the devbox recipe and the owner's check

**Files:**
- Create:
  - `scripts/smoke-docker-web.sh`, sourced by `scripts/smoke-docker.sh` after the existing checks;
  - `scripts/e2e-web.sh`;
  - `web/vitest.e2e.config.ts`;
  - `web/src/lib/adapters/live/e2e/conversation.e2e.ts`;
  - `docs/install/devbox.md`.
- Modify:
  - `docker/Dockerfile` (the `web` stage, `DUNE_WEB_DIR`);
  - `.dockerignore` (`web/build`, `web/.svelte-kit`);
  - `scripts/smoke-docker.sh`;
  - `docs/install/docker.md`: "Reaching it from your devices" points to the recipe for a domain, and the configuration table lists `DUNE_WEB_DIR` and the two static limits;
  - `docs/DESIGN.md` §25.1: one line saying the daemon serves the PWA;
  - `docs/ROADMAP.md`: the A2 row links this plan and the spec.

**Interfaces:**
- Consumes: Tasks 1 and 2.
- Produces:
  - **The image.** A `web` stage `FROM oven/bun:<tag>@sha256:<multi-arch index digest>`, pinned the same way as the other bases, with the update recipe in the comment.
    - It copies `Cargo.toml` (the PWA reads its version from `../Cargo.toml`) and `web/`.
    - It runs `bun install --frozen-lockfile`, then `VITE_DUNE_ADAPTER=live bun run build`.
    - The final stage copies `/src/web/build` to `/usr/share/dune/web` and sets `ENV DUNE_WEB_DIR=/usr/share/dune/web`.
  - **`scripts/e2e-web.sh`:**
    1. builds `dune` (`cargo build -p dune-daemon`);
    2. starts `dune serve --unsandboxed-agents --insecure-http --listen 127.0.0.1:<free port> --data-dir <temp>`, after `dune owner set-password --stdin`;
    3. runs `bunx vitest run --config web/vitest.e2e.config.ts` with `DUNE_E2E_URL` and `DUNE_E2E_PASSWORD`;
    4. stops the daemon on exit.

    It is not part of `scripts/verify.sh` *(plan call: it needs a built binary and spawns agents)*. CI may add it later.
  - **`web/vitest.e2e.config.ts`** includes only `src/**/*.e2e.ts`, in the `node` environment. The default `vite.config.ts` test run never sees these files.
  - **`conversation.e2e.ts`** drives `startLive` with Node's `fetch` and a `connect` that adds the login's cookie as a header.

- [ ] **Step 1: Write the failing real-daemon test.** `conversation.e2e.ts`:
  - `a_conversation_round_trips_against_a_real_daemon`:
    1. log in;
    2. add the profile `fake` (`engine: acp-command`, `command: ["<dune bin>", "acp", "fake"]`) with a raw `transport.send`;
    3. `create('acp-command', 'hi')`, then `send(id, 'hi')`;
    4. `messages(id)` ends with an agent message containing `echo:` and `hi`, and `list()` holds the conversation.
  - `the_conversation_survives_a_reconnect`: the test closes the socket mid-turn (fake prompt `sleep 3`); the transport resumes; the final message arrives once.

  Run: `scripts/e2e-web.sh`. Expected: FAIL before the script and config exist, then PASS once they do; the adapters come from Task 2. Commit the files with `test(web): conversations against a real daemon`.
- [ ] **Step 2: Write the smoke checks.** `check_web` in `scripts/smoke-docker-web.sh`, against the `dune-smoke` stack on port 17420:
  - `GET /` → 200, `text/html`, `cache-control: no-cache`;
  - the first `/_app/immutable/…` URL in that page → `cache-control: public, max-age=31536000, immutable`;
  - `GET /service-worker.js` → `no-cache` (skip with a note when the build has no worker);
  - `GET /p/smoke/docs` → 200 `text/html`;
  - `GET /_app/immutable/missing.js` → 404;
  - after a login, `GET /v1/auth/session` with the cookie → 200;
  - **the origin check:** a WebSocket upgrade from `curl` with `Origin: http://evil.invalid` → 403, and with an allowed origin (the smoke sets `DUNE_ALLOWED_ORIGINS=http://127.0.0.1:17420`) → `101`.

  Run: `DOCKER_HOST=ssh://<devbox> scripts/smoke-docker.sh`. Expected: `smoke ok`.
- [ ] **Step 3: Write the devbox recipe** `docs/install/devbox.md`, with placeholders only:
  1. **DNS:** an A (and AAAA) record for `<domain>` pointing at `<devbox>`; ports 80 and 443 open for Let's Encrypt.
  2. **Caddy on the host**, from the distribution's package, with `/etc/caddy/Caddyfile`:
     ```
     <domain> {
         reverse_proxy 127.0.0.1:7420
         header Strict-Transport-Security "max-age=31536000"
     }
     ```
     Caddy gets and renews the certificate, upgrades WebSockets, and sets `X-Forwarded-For`.
  3. **dune's `.env`:** `DUNE_BIND=127.0.0.1`, `DUNE_ALLOWED_ORIGINS=https://<domain>`, `DUNE_TRUSTED_PROXIES=172.30.42.1`, no `DUNE_INSECURE_HTTP`. Then `docker compose up -d --build`.
  4. **The check:** `curl -sI https://<domain>/` (200, `no-cache`), and `curl -si -H 'Origin: https://<domain>' -H 'Connection: Upgrade' -H 'Upgrade: websocket' -H 'Sec-WebSocket-Version: 13' -H 'Sec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==' --http1.1 https://<domain>/v1/ws` → 401 (allowed origin, no token; `--http1.1` because over HTTP/2 curl drops the upgrade headers). A 403 means the origin is not in `DUNE_ALLOWED_ORIGINS`; a 400 means the upgrade headers did not reach dune (a proxy problem).
  5. **Engines and profiles until plan 6 has screens for them:**
     - install Claude Code and Codex by hand (the commands in `docker.md`, "Install an engine"; through the API once plan 3 Task 13 lands);
     - log in with the account `default`;
     - create the profiles with `dune client`: `{"kind":"engine.profile.add","name":"claude-code","engine":"claude-code","account":"default","model":null,"command":null}`, and the same for `codex`.
  6. **What is live in this build:** sign-in and Home conversations. Projects, teams, machines and settings still show the local demo data until plan 6. Onboarding is simulated and kept in the browser.
  7. **Troubleshooting:**
     - "offline" forever → the origin check above;
     - a login that does not stick → the page is not on HTTPS (the cookie is `Secure`);
     - every client seen as the proxy → `DUNE_TRUSTED_PROXIES`.

  Update `docker.md`, DESIGN §25.1 and the ROADMAP row as listed in Files. Run `timeout 5 wl-copy < docs/DESIGN.md || true`.
- [ ] **Step 4: Run the gate.** Run `scripts/verify.sh`. Expected: exit 0.
- [ ] **Step 5: Commit.** `git commit -m "build(docker): build and serve the PWA" -- docker .dockerignore scripts/smoke-docker.sh scripts/smoke-docker-web.sh`, then `git commit -m "docs: devbox deploy with a domain and TLS" -- docs/install docs/DESIGN.md docs/ROADMAP.md`.
- [ ] **Step 6: The owner's check (manual, not automated; it blocks nothing).** This is plan 2 Task 15 Step 7, run through the PWA where the PWA can, with the items carried over from the PR #4 body. The automated steps above are complete without it. The owner runs it in the morning on the devbox, at `https://<domain>`, after the recipe:
  - **Engines.** Install Claude Code and Codex for the agent user, log in to each, and create the `claude-code` and `codex` profiles (recipe step 5).
  - **Claude, through the PWA:**
    - sign in;
    - finish the simulated onboarding;
    - start a Home conversation with Claude Code and prompt it;
    - send a second message while it works (a steer);
    - stop it with `dune client` (`session.stop`), since the conversation view has no stop;
    - restart the daemon mid-turn (`docker compose exec dune pkill -u dune -f 'dune serve'`; the launcher restarts serve), and see the answer go on in the PWA after the reconnect, with nothing doubled;
    - close it with `dune client` (`session.close`), then send from the PWA and see it resume.
  - **Codex:** the same through the PWA.
  - **Carried over from plan 2:**
    - Claude echoes the prompt uuid;
    - `/compact` is answered: checked with `dune client` `session.prompt`, since the PWA never forwards engine commands (spec §9.3);
    - Codex `developerInstructions` reaches the thread (fallback: first-turn prepend);
    - capture recorded fixtures of both engines for the adapter tests.
  - **The phone:** open `https://<domain>` on the phone, hold a short conversation, lock the phone for a minute, unlock it, and see the conversation catch up.

  Record the result in the PR description. A failure becomes a `bugfix/*` branch with a regression test (ROADMAP §3 rule 2).
