<script lang="ts">
import Checkbox from './Checkbox.svelte';

let {
  name,
  description,
  logo,
  checked = $bindable(false),
  onchange,
}: {
  name: string;
  description: string;
  logo: string;
  checked?: boolean;
  onchange?: (checked: boolean) => void;
} = $props();

const id = $props.id();
</script>

<label class={['row', { checked }]}>
  <Checkbox label={name} bind:checked describedby="{id}-desc" {onchange} />
  <img class="logo" src={logo} alt="" width="24" height="24" />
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
