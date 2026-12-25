<script lang="ts">
import type { WorkItemState } from '../../proto/index.ts';
import { STATE_COLOR, STATE_LABEL } from './work-tone.ts';

/** A work item's state as a 12px pixel glyph: dashed for backlog, filling up as it moves, a cross when blocked. */
let { state }: { state: WorkItemState } = $props();
</script>

<span class="glyph" data-state={state} style:--tone={STATE_COLOR[state]} role="img" aria-label={STATE_LABEL[state]}>
  <span class="fill"></span>
</span>

<style>
  .glyph {
    position: relative;
    display: inline-block;
    flex: none;
    width: 12px;
    height: 12px;
    border: 2px solid var(--tone);
  }

  .glyph[data-state='backlog'] {
    border-style: dashed;
  }

  .fill {
    position: absolute;
    inset: 2px;
  }

  /* Half filled while it is worked on, nearly full in review, full when done. */
  .glyph[data-state='in_progress'] .fill {
    right: 50%;
    background: var(--tone);
  }

  .glyph[data-state='review'] .fill {
    background: var(--tone);
    clip-path: polygon(0 0, 100% 0, 100% 50%, 50% 50%, 50% 100%, 0 100%);
  }

  .glyph[data-state='done'] .fill,
  .glyph[data-state='blocked'] .fill {
    inset: 0;
    background: var(--tone);
  }

  .glyph[data-state='done'] {
    background: var(--tone);
  }

  /* Blocked: a pixel cross. */
  .glyph[data-state='blocked'] .fill {
    inset: 1px;
    background:
      linear-gradient(var(--tone), var(--tone)) center / 100% 2px no-repeat,
      linear-gradient(var(--tone), var(--tone)) center / 2px 100% no-repeat;
    transform: rotate(45deg);
  }
</style>
