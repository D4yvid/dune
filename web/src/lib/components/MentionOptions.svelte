<script lang="ts">
import Avatar from './Avatar.svelte';
import Icon from './Icon.svelte';
import { KIND_TITLE, type Mentionable } from './mentionables.ts';

/** The @ picker's list, grouped by kind; the field keeps focus and points at the chosen row. */
let {
  listId,
  options,
  chosen,
  onpick,
}: {
  listId: string;
  options: Mentionable[];
  chosen: number;
  onpick: (mention: Mentionable) => void;
} = $props();
</script>

<ul class="options" id={listId} role="listbox" aria-label="Mention">
  {#each options as mention, i (`${mention.kind}:${mention.id}`)}
    {#if mention.kind !== options[i - 1]?.kind}<li class="group" role="presentation">{KIND_TITLE[mention.kind]}</li>{/if}
    <!-- The field keeps focus (aria-activedescendant); a click still picks. -->
    <li
      id="{listId}-{i}"
      role="option"
      aria-selected={i === chosen}
      aria-label={mention.label}
      onpointerdown={(event) => {
        event.preventDefault();
        onpick(mention);
      }}
    >
      <span class="lead" aria-hidden="true">
        {#if mention.kind === 'agent'}<Avatar name={mention.label} src={mention.picture ?? null} size={18} />{:else}<Icon
            name={mention.icon}
          />{/if}
      </span>
      <span class="label">{mention.label}</span>
      {#if mention.detail}<span class="detail">{mention.detail}</span>{/if}
    </li>
  {/each}
</ul>

<style>
  .options {
    position: absolute;
    bottom: 100%;
    left: 0;
    z-index: 2;
    width: min(420px, 100%);
    max-height: 320px;
    margin: 0 0 var(--space-2);
    padding: var(--space-2) 0;
    overflow-y: auto;
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    list-style: none;
  }

  .group {
    padding: var(--space-3) var(--space-5) var(--space-2);
    color: var(--grey);
    text-transform: uppercase;
  }

  [role='option'] {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: 32px;
    padding: 0 var(--space-5);
    cursor: pointer;
  }

  [role='option'][aria-selected='true'] {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .lead {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 18px;
  }

  .label {
    flex: none;
  }

  .detail {
    min-width: 0;
    overflow: hidden;
    color: var(--grey);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
