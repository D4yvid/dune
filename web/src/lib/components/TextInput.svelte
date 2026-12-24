<script lang="ts">
import type { HTMLInputAttributes } from 'svelte/elements';

type Props = Omit<HTMLInputAttributes, 'value'> & {
  label: string;
  /** Keep the label for screen readers only, when the placeholder says enough. */
  hideLabel?: boolean;
  value?: string;
  invalid?: boolean;
  describedby?: string;
};

let {
  label,
  hideLabel = false,
  value = $bindable(''),
  invalid = false,
  describedby,
  type = 'text',
  ...rest
}: Props = $props();

const id = $props.id();
</script>

<label class={['label', { hidden: hideLabel }]} for={id}>{label}</label>
<input
  class="input"
  {id}
  {type}
  bind:value
  aria-invalid={invalid ? 'true' : undefined}
  aria-describedby={describedby}
  {...rest}
/>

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

  .input {
    display: block;
    width: 100%;
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--bg3);
    background: var(--bg0);
    color: var(--fg-bright);
    font-family: inherit;
    font-size: var(--text);
  }

  .input::placeholder {
    color: var(--grey-dim);
  }

  .input:hover {
    border-color: var(--grey-dim);
  }

  .input[aria-invalid='true'] {
    --ring-color: var(--red);
    border-color: var(--red);
  }

  /* The focus ring takes the border's place, so the field shows one ring. */
  :global(html[data-focus-ring]) .input:focus-visible {
    border-color: transparent;
  }
</style>
