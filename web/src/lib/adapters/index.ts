import { type AuthAdapter, deviceName, liveAuth, localAuth } from './auth.ts';
import { browserStorage, localStore } from './local-store.ts';
import { type ConversationsAdapter, localConversations } from './conversations.ts';
import { localProjects, type ProjectsAdapter } from './projects.ts';
import { localSetup, type SetupAdapter } from './setup.ts';

/**
 * `local` (the default for now) runs the whole UI in the browser, with data
 * in local storage, so the frontend is built before its features are wired
 * to the daemon. `live` talks to the daemon: VITE_DUNE_ADAPTER=live.
 */
const mode = import.meta.env.VITE_DUNE_ADAPTER ?? 'local';
const store = localStore(browserStorage());
const device = deviceName(typeof navigator === 'undefined' ? '' : navigator.userAgent);

export const auth: AuthAdapter =
  mode === 'live'
    ? liveAuth((input, init) => fetch(input, init), device, store)
    : localAuth(store, device);

/** Onboarding choices and installs; local until the daemon has `engine.*` and `tool.*`. */
export const setup: SetupAdapter = localSetup(store);

/** The projects in the rail: local in both modes until the daemon has a project API. */
export const projects: ProjectsAdapter = localProjects(store);

/** Conversations without a project (Home): local in both modes until the daemon has them. */
export const conversations: ConversationsAdapter = localConversations(store);
