<script lang="ts">
import Icon from './Icon.svelte';

/** Files attached to a message being written, each removable. */
let { files = $bindable() }: { files: File[] } = $props();
</script>

{#if files.length > 0}
  <ul class="files" aria-label="Attachments">
    {#each files as file, i (i)}
      <li class="file">
        <Icon name="file-text" />
        <span class="name">{file.name}</span>
        <button
          type="button"
          class="remove"
          aria-label="Remove {file.name}"
          onclick={() => (files = files.filter((_, j) => j !== i))}><Icon name="close" /></button
        >
      </li>
    {/each}
  </ul>
{/if}

<style>
  .files {
    display: flex;
    flex-basis: 100%;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .file {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    max-width: 240px;
    padding-left: var(--space-3);
    border: 1px solid var(--bg3);
    background: var(--bg0);
    color: var(--fg);
    font-size: var(--text-small);
  }

  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .remove {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 0;
    background: transparent;
    color: var(--grey);
    cursor: pointer;
  }

  .remove:hover {
    color: var(--fg-bright);
  }
</style>
