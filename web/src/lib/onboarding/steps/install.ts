import type { InstallStatus } from '../../components/AgentCard.svelte';

/** One engine's install, as the agents step shows it. */
export type Install = { status: InstallStatus; progress: number };
