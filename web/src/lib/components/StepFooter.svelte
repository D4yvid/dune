<script lang="ts">
import Button from './Button.svelte';

let {
  step,
  total,
  onback,
  onskip,
  oncontinue,
}: {
  /** Zero-based. */
  step: number;
  total: number;
  onback: () => void;
  onskip: () => void;
  oncontinue: () => void;
} = $props();
</script>

<footer class="footer">
  <span class="count">Step {step + 1} of {total}</span>
  <div class="actions">
    {#if step > 0}<Button onclick={onback}>Back</Button>{/if}
    <Button onclick={onskip}>Skip</Button>
    <Button variant="primary" onclick={oncontinue}>Continue</Button>
  </div>
</footer>

<style>
  .footer {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    padding: var(--space-5) var(--space-7);
    padding-bottom: calc(var(--space-5) + var(--pwa-safe-bottom, 0px));
    border-top: 1px solid var(--bg3);
  }

  .count {
    color: var(--grey);
  }

  .actions {
    display: flex;
    gap: var(--space-4);
    margin-left: auto;
  }
</style>
