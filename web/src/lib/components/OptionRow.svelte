<script lang="ts">
import Checkbox from './Checkbox.svelte';
import Icon from './Icon.svelte';

let {
  name,
  description,
  logo,
  checked = $bindable(false),
  onchange,
}: {
  name: string;
  description: string;
  /** The official logo; without one, a package glyph. */
  logo?: string;
  checked?: boolean;
  onchange?: (checked: boolean) => void;
} = $props();

const id = $props.id();
</script>

<label class={['row', { checked }]}>
  <Checkbox label={name} bind:checked describedby="{id}-desc" {onchange} />
  {#if logo}<img class="logo" src={logo} alt="" width="24" height="24" />{:else}<span class="logo glyph"><Icon name="archive" /></span>{/if}
  <span class="text">
    <span class="name">{name}</span>
    <span class="desc" id="{id}-desc">{description}</span>
  </span>
</label>

<style>
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-5);
    padding: var(--space-4) var(--space-5);
    border-left: var(--accent-w) solid transparent;
    cursor: pointer;
  }

  .row:hover {
    background: var(--bg1);
  }

  .checked {
    border-left-color: var(--purple);
    background: var(--bg0);
  }

  .logo {
    flex: none;
  }

  .glyph {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    color: var(--grey);
  }

  .text {
    display: grid;
    min-width: 0;
  }

  .name {
    color: var(--fg-bright);
  }

  .desc {
    overflow: hidden;
    color: var(--grey);
    font-size: var(--text-small);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
