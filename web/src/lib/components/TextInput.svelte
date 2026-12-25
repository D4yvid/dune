<script lang="ts">
import type { Snippet } from 'svelte';
import type { HTMLInputAttributes } from 'svelte/elements';

type Props = Omit<HTMLInputAttributes, 'value'> & {
  label: string;
  /** Keep the label for screen readers only, when the placeholder says enough. */
  hideLabel?: boolean;
  value?: string;
  invalid?: boolean;
  describedby?: string;
  /** Before the text: an icon, a picture. */
  start?: Snippet;
  /** After the text: an icon or an icon button (clear, show password). */
  end?: Snippet;
};

let {
  label,
  hideLabel = false,
  value = $bindable(''),
  invalid = false,
  describedby,
  type = 'text',
  start,
  end,
  ...rest
}: Props = $props();

const id = $props.id();
</script>

<label class={['label', { hidden: hideLabel }]} for={id}>{label}</label>
<div class="control" data-invalid={invalid}>
  {#if start}<span class="slot">{@render start()}</span>{/if}
  <input
    class="input"
    {id}
    {type}
    bind:value
    aria-invalid={invalid ? 'true' : undefined}
    aria-describedby={describedby}
    {...rest}
  />
  {#if end}<span class="slot">{@render end()}</span>{/if}
</div>

<style>
  .label {
    display: block;
    margin-bottom: var(--space-2);
    color: var(--grey);
  }

  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  /* The box is the control, so icons sit inside the border with the text. */
  .control {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    height: var(--field-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--bg3);
    background: var(--bg0);
  }

  .control:hover {
    border-color: var(--grey-dim);
  }

  .control[data-invalid='true'] {
    --ring-color: var(--red);
    border-color: var(--red);
  }

  .slot {
    display: flex;
    flex: none;
    align-items: center;
    color: var(--grey);
  }

  .input {
    flex: 1;
    min-width: 0;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--fg-bright);
    font-family: inherit;
    font-size: var(--text);
  }

  .input::placeholder {
    color: var(--grey-dim);
  }

  /* One ring, on the box: the field inside draws none. */
  :global(html[data-focus-ring]) .input:focus-visible {
    outline: none;
  }

  :global(html[data-focus-ring]) .control:has(.input:focus-visible) {
    border-color: transparent;
    outline: 2px solid var(--ring-color, var(--purple));
    outline-offset: -2px;
  }
</style>
