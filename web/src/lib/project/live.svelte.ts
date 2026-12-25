import { onMount } from 'svelte';
import { workspace } from '../adapters/index.ts';

/** A revision that ticks whenever the workspace changes; read it in `$derived.by` to re-read. */
export function liveWorkspace() {
  let revision = $state(0);

  onMount(() => workspace.subscribe(() => revision++));

  return {
    get revision() {
      return revision;
    },
  };
}

/** Whether a thread holds an approval still waiting for the owner. */
export function pendingIn(threadId: string): boolean {
  return workspace
    .messages(threadId)
    .some(
      (m) =>
        m.parts.some((p) => p.kind === 'approval') && workspace.approvalState(m.id) === 'pending',
    );
}

/** The project's first channel, the page wide screens open for the project. */
export function firstChannelPath(projectId: string): string | null {
  const channel = workspace.threads(projectId).find((t) => t.parent === null);

  return channel ? `/p/${projectId}/c/${channel.id}` : null;
}
