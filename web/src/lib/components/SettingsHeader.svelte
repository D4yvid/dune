<script lang="ts">
import type { Snippet } from 'svelte';
import Icon from './Icon.svelte';

/**
 * What a settings page is about (an agent, a machine): its picture, its name, a line under it,
 * and actions on the right. With `onrename`, the name is a button with a pencil that turns into
 * a field with confirm and discard; `onrename` answers an error in words, or null.
 */
let {
  name,
  subtitle,
  picture,
  actions,
  onrename,
}: {
  name: string;
  subtitle?: string;
  picture?: Snippet;
  actions?: Snippet;
  onrename?: (name: string) => string | null;
} = $props();

let editing = $state(false);
let draft = $state('');
let error = $state<string | null>(null);

const start = () => {
  draft = name;
  error = null;
  editing = true;
};

const confirm = () => {
  error = onrename?.(draft.trim()) ?? null;

  if (!error) editing = false;
};

const focus = (input: HTMLInputElement) => {
  input.focus();
  input.select();
};
</script>

<header class="head">
  {#if picture}<span class="picture">{@render picture()}</span>{/if}
  <div class="text">
    {#if editing}
      <form
        class="field"
        data-invalid={!!error}
        onsubmit={(e) => {
          e.preventDefault();
          confirm();
        }}
      >
        <input
          class="input"
          aria-label="Name"
          bind:value={draft}
          {@attach focus}
          onkeydown={(e) => e.key === 'Escape' && (editing = false)}
        />
        <button type="submit" class="icon-button ok" aria-label="Save the name"><Icon name="check" /></button>
        <button type="button" class="icon-button" aria-label="Discard" onclick={() => (editing = false)}><Icon name="close" /></button>
      </form>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    {:else if onrename}
      <button type="button" class="name rename" aria-label="Rename {name}" onclick={start}>
        <span>{name}</span><Icon name="pencil" />
      </button>
    {:else}
      <p class="name">{name}</p>
    {/if}
    {#if subtitle && !editing}<p class="subtitle">{subtitle}</p>{/if}
  </div>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</header>

<style>
  .head {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    padding-bottom: var(--space-5);
    border-bottom: 1px solid var(--bg2);
  }

  .picture {
    display: flex;
    flex: none;
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  p {
    margin: 0;
  }

  .name {
    color: var(--fg-bright);
    font-size: var(--text);
  }

  .rename {
    display: inline-flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: 32px;
    padding: 0;
    border: 0;
    background: none;
    font-family: inherit;
    cursor: pointer;
  }

  .rename :global(.icon) {
    color: var(--grey-dim);
  }

  .rename:hover :global(.icon) {
    color: var(--purple);
  }

  .subtitle {
    color: var(--grey);
  }

  .field {
    display: flex;
    align-items: center;
    max-width: 360px;
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  .field[data-invalid='true'] {
    border-color: var(--red);
  }

  .input {
    flex: 1;
    min-width: 0;
    height: var(--field-height);
    padding: 0 var(--space-4);
    border: 0;
    outline: none;
    background: none;
    color: var(--fg-bright);
    font: inherit;
    font-size: var(--text);
  }

  .icon-button {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border: 0;
    background: none;
    color: var(--grey);
    cursor: pointer;
  }

  .icon-button:hover {
    background: var(--bg1);
    color: var(--fg-bright);
  }

  .ok:hover {
    color: var(--green);
  }

  .error {
    margin-top: var(--space-2);
    color: var(--red);
    font-size: var(--text-small);
  }

  .actions {
    display: flex;
    flex: none;
    gap: var(--space-3);
  }
</style>
