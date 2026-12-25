<script lang="ts">
import Icon from './Icon.svelte';
import TextInput from './TextInput.svelte';

/** A search box: the search icon at the start, a clear button at the end once there is text. */
let {
  label,
  placeholder,
  value = $bindable(''),
}: { label: string; placeholder?: string; value?: string } = $props();
</script>

<TextInput {label} hideLabel type="search" placeholder={placeholder ?? label} bind:value>
  {#snippet start()}<Icon name="search" />{/snippet}
  {#snippet end()}
    {#if value}
      <button type="button" class="clear" aria-label="Clear search" onclick={() => (value = '')}><Icon name="close" /></button>
    {/if}
  {/snippet}
</TextInput>

<style>
  .clear {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--grey);
    cursor: pointer;
  }

  .clear:hover {
    color: var(--fg-bright);
  }

  /* The clear button replaces the browser's own. */
  :global(input[type='search']::-webkit-search-cancel-button) {
    display: none;
  }
</style>
