<script lang="ts">
import { Popover } from 'bits-ui';
import type { Mentionable } from '../../components/mentionables.ts';
import MentionPreview from './MentionPreview.svelte';

/** A mention's preview card, opened beside its chip. */
let {
  projectId,
  mention,
  near,
  open = $bindable(false),
}: { projectId: string; mention: Mentionable; near: HTMLElement; open?: boolean } = $props();
</script>

<Popover.Root bind:open>
  <Popover.Portal>
    <Popover.Content
      onclick={(event) => {
        // Following a link out of the card (a message, Open) closes it.
        if (event.target instanceof Element && event.target.closest('a, [role="link"]')) open = false;
      }}
      side="bottom" align="start" sideOffset={6} collisionPadding={8} customAnchor={near} class="preview-popover">
      <MentionPreview {projectId} {mention} />
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>

<style>
  :global(.preview-popover) {
    z-index: 55;
    outline: none;
  }
</style>
