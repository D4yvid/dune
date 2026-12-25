<script lang="ts">
import { DropdownMenu } from 'bits-ui';
import Icon from './Icon.svelte';

/** The composer's +: a menu to take a picture with the camera or pick files, handing back what was chosen. */
let { onfiles }: { onfiles: (files: File[]) => void } = $props();

let camera = $state<HTMLInputElement | null>(null);
let picker = $state<HTMLInputElement | null>(null);

function take(event: Event & { currentTarget: HTMLInputElement }) {
  onfiles([...(event.currentTarget.files ?? [])]);
  event.currentTarget.value = '';
}
</script>

<DropdownMenu.Root>
  <DropdownMenu.Trigger class="composer-button" aria-label="Attach">
    <Icon name="plus" />
  </DropdownMenu.Trigger>
  <DropdownMenu.Portal>
    <DropdownMenu.Content class="dune-menu" side="top" align="start" sideOffset={4}>
      <DropdownMenu.Item class="dune-menu-item" onSelect={() => camera?.click()}>
        <Icon name="camera" />Take a picture
      </DropdownMenu.Item>
      <DropdownMenu.Item class="dune-menu-item" onSelect={() => picker?.click()}>
        <Icon name="attachment" />Pick a file
      </DropdownMenu.Item>
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>
<input class="visually-hidden" type="file" accept="image/*" capture="environment" tabindex="-1" bind:this={camera} onchange={take} />
<input class="visually-hidden" type="file" multiple tabindex="-1" bind:this={picker} onchange={take} />

<style>
  :global(.dune-menu) {
    z-index: 50;
    min-width: 180px;
    padding: var(--space-2) 0;
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  :global(.dune-menu-item) {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: 36px;
    padding: 0 var(--space-5);
    color: var(--fg);
    cursor: pointer;
  }

  :global(.dune-menu-item[data-highlighted]) {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }
</style>
