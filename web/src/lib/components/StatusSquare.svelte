<script lang="ts" module>
import type { AgentStatus } from '../proto/AgentStatus.ts';

export type Status = AgentStatus | 'offline';

const LABELS: Record<Status, string> = {
  working: 'working',
  idle: 'idle',
  waiting_owner: 'waiting on you',
  error: 'error',
  offline: 'offline',
};
</script>

<script lang="ts">
  let { status, size = 8 }: { status: Status; size?: 8 | 10 } = $props();
</script>

<span
  class="sq"
  role="img"
  aria-label={LABELS[status]}
  data-status={status}
  style:width="{size}px"
  style:height="{size}px"
></span>

<style>
  .sq {
    display: inline-block;
    flex: none;
    background: var(--grey-dim);
  }

  .sq[data-status='working'] {
    background: var(--yellow);
  }

  .sq[data-status='idle'],
  .sq[data-status='waiting_owner'] {
    background: var(--green);
  }

  .sq[data-status='error'] {
    background: var(--red);
  }
</style>
