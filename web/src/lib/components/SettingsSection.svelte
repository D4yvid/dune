<script lang="ts">
/** A section's title on a settings page: larger and bold, with a rule on both sides of it. */
let { title }: { title: string } = $props();
</script>

<h2 class="section"><span class="title">{title}</span></h2>

<style>
  .section {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    margin: calc(2 * var(--space-7)) 0 var(--space-3);
    color: var(--fg-bright);
    font-size: var(--text);
    font-weight: 700;
  }

  .section:first-child {
    margin-top: var(--space-3);
  }

  /* Like a fieldset's legend: a short rule before, the rest of the line after. */
  .section::before,
  .section::after {
    height: 1px;
    background: var(--bg3);
    content: '';
  }

  .section::before {
    flex: none;
    width: var(--space-6);
  }

  .section::after {
    flex: 1;
  }

  .title {
    flex: none;
  }
</style>
