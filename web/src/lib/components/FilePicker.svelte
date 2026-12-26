<script lang="ts" module>
/** A file or folder the picker lists. */
export type PickerEntry = { name: string; path: string; dir: boolean };
</script>

<script lang="ts">
import Button from './Button.svelte';
import Icon from './Icon.svelte';

/**
 * A small file manager: a path to climb, a folder's entries to open, and a choice. `pick` says
 * what may be chosen: a folder (the one open) or a file (the one selected).
 */
let {
  label,
  list,
  start,
  pick = 'folder',
  onpick,
  oncancel,
}: {
  label: string;
  list: (path: string) => PickerEntry[];
  /** The folder it opens on. */
  start: string;
  pick?: 'folder' | 'file';
  onpick: (path: string) => void;
  oncancel?: () => void;
} = $props();

let at = $state('');
let chosen = $state<string | null>(null);
const here = $derived(at || start);
const entries = $derived(list(here));
/** `/home/owner` as its folders, each one a step back up. */
const crumbs = $derived(
  here
    .split('/')
    .filter(Boolean)
    .map((name, i, parts) => ({ name, path: `/${parts.slice(0, i + 1).join('/')}` })),
);
const choice = $derived(pick === 'folder' ? here : chosen);

const open = (path: string) => {
  at = path;
  chosen = null;
};

const choose = (entry: PickerEntry) => {
  if (entry.dir) open(entry.path);
  else if (pick === 'file') chosen = entry.path;
};
</script>

<div class="picker" role="group" aria-label={label}>
  <nav class="path" aria-label="Path">
    <button type="button" class="crumb" onclick={() => open('/')}>/</button>
    {#each crumbs as crumb, i (crumb.path)}
      {#if i > 0}<span class="sep">/</span>{/if}
      <button type="button" class="crumb" aria-current={crumb.path === here ? 'location' : undefined} onclick={() => open(crumb.path)}
        >{crumb.name}</button
      >
    {/each}
  </nav>
  <ul class="entries">
    {#each entries as entry (entry.path)}
      <li>
        <button
          type="button"
          class={['entry', { chosen: entry.path === chosen, off: !entry.dir && pick === 'folder' }]}
          disabled={!entry.dir && pick === 'folder'}
          aria-pressed={entry.dir ? undefined : entry.path === chosen}
          onclick={() => choose(entry)}
        >
          <Icon name={entry.dir ? 'folder' : 'file'} />
          <span class="name">{entry.name}</span>
          {#if entry.dir}<Icon name="chevron-right" />{/if}
        </button>
      </li>
    {:else}
      <li class="empty">Nothing here.</li>
    {/each}
  </ul>
  <footer class="foot">
    <span class="choice">{choice ?? 'Select a file'}</span>
    {#if oncancel}<Button onclick={oncancel}>Cancel</Button>{/if}
    <Button variant="primary" disabled={!choice} onclick={() => choice && onpick(choice)}>
      {pick === 'folder' ? 'Use this folder' : 'Use this file'}
    </Button>
  </footer>
</div>

<style>
  .picker {
    display: grid;
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  .path {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--bg2);
  }

  .crumb {
    min-height: 32px;
    padding: 0 var(--space-2);
    border: 0;
    background: none;
    color: var(--grey);
    font: inherit;
    cursor: pointer;
  }

  .crumb:hover,
  .crumb[aria-current] {
    color: var(--fg-bright);
  }

  .sep {
    color: var(--grey-dim);
  }

  .entries {
    max-height: 280px;
    margin: 0;
    padding: var(--space-2) 0;
    overflow-y: auto;
    list-style: none;
  }

  .entry {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    width: 100%;
    min-height: 36px;
    padding: 0 var(--space-5);
    border: 0;
    background: none;
    color: var(--fg);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .entry:hover:not(:disabled) {
    background: var(--bg1);
  }

  .chosen {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .off {
    color: var(--grey-dim);
    cursor: default;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty {
    padding: var(--space-3) var(--space-5);
    color: var(--grey-dim);
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3);
    border-top: 1px solid var(--bg2);
  }

  .choice {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--grey);
    font-size: var(--text-small);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
