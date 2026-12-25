<script lang="ts">
import type { Snippet } from 'svelte';
import Icon from './Icon.svelte';
import type { TextSize } from './text-size.ts';

let {
  size = 'default',
  href,
  open = $bindable(),
  children,
  trailing,
}: {
  size?: TextSize;
  /** Makes the label a link to a page for the whole section. */
  href?: string;
  /** Given, the header folds its section: a chevron shows and toggles it. */
  open?: boolean;
  children: Snippet;
  trailing?: Snippet;
} = $props();

const toggle = () => {
  open = !open;
};
</script>

<div class="sec" data-text={size}>
  {#if href}
    <a class="label link" {href}>{@render children()}</a>
    {#if open !== undefined}
      <button class="chevron" type="button" aria-expanded={open} aria-label="Fold section" onclick={toggle}
        ><Icon name={open ? 'chevron-down' : 'chevron-right'} /></button
      >
    {/if}
  {:else if open !== undefined}
    <button class="label toggle" type="button" aria-expanded={open} onclick={toggle}
      >{@render children()}<span class="chevron"><Icon name={open ? 'chevron-down' : 'chevron-right'} /></span></button
    >
  {:else}
    <span class="label">{@render children()}</span>
  {/if}
  {#if trailing}
    <span class="trailing">{@render trailing()}</span>
  {/if}
</div>

<style>
  .sec {
    font-size: var(--size);
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-6) var(--space-2);
    letter-spacing: 0.05em;
    font-weight: 700;
    color: var(--fg);
  }

  .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .link {
    color: inherit;
    text-decoration: none;
  }

  .link:hover {
    color: var(--fg-bright);
    text-decoration: underline;
  }

  .toggle {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-3);
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    letter-spacing: inherit;
    text-align: left;
    cursor: pointer;
  }

  .toggle:hover {
    color: var(--fg-bright);
  }

  /* The chevron stays quiet until the header is pointed at or folded. */
  .chevron {
    display: flex;
    padding: 0;
    border: 0;
    background: none;
    color: var(--grey);
    cursor: pointer;
    opacity: 0;
  }

  .sec:hover .chevron,
  .chevron:focus-visible,
  .toggle:focus-visible .chevron,
  [aria-expanded='false'] .chevron,
  .chevron[aria-expanded='false'] {
    opacity: 1;
  }

  .trailing {
    margin-left: auto;
  }
</style>
