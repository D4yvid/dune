<script lang="ts">
type Choice = {
  value: string;
  label: string /** A logo or picture beside the label. */;
  image?: string;
};

let {
  legend,
  choices,
  value = $bindable(''),
  hideLegend = false,
  onchange,
}: {
  legend: string;
  choices: Choice[];
  value?: string;
  /** Keep the legend for screen readers only. */
  hideLegend?: boolean;
  onchange?: (value: string) => void;
} = $props();

const name = $props.id();
</script>

<fieldset class="group">
  <legend class={['legend', { 'visually-hidden': hideLegend }]}>{legend}</legend>
  {#each choices as choice (choice.value)}
    <label class="choice">
      <input
        class="native"
        type="radio"
        {name}
        value={choice.value}
        checked={value === choice.value}
        onchange={() => {
          value = choice.value;
          onchange?.(choice.value);
        }}
      />
      <span class="dot" aria-hidden="true"></span>
      {#if choice.image}<img src={choice.image} alt="" width="18" height="18" />{/if}
      <span class="text">{choice.label}</span>
    </label>
  {/each}
</fieldset>

<style>
  .group {
    display: grid;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    border: 0;
  }

  .legend {
    margin-bottom: var(--space-3);
    color: var(--grey);
  }

  .choice {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: 32px;
    color: var(--fg);
    cursor: pointer;
  }

  .native {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }

  /* Square, like everything else: a frame with a filled square when chosen. */
  .dot {
    display: inline-grid;
    flex: none;
    place-items: center;
    width: 16px;
    height: 16px;
    border: 2px solid var(--grey-dim);
  }

  .native:checked + .dot {
    border-color: var(--purple);
  }

  .native:checked + .dot::after {
    content: '';
    width: 6px;
    height: 6px;
    background: var(--purple);
  }

  .native:checked ~ .text {
    color: var(--fg-bright);
  }

  :global(html[data-focus-ring]) .native:focus-visible + .dot {
    outline: 2px solid var(--ring-color, var(--purple));
    outline-offset: 2px;
  }
</style>
