<script lang="ts">
import Button from './Button.svelte';
import Icon from './Icon.svelte';

let {
  title,
  summary,
  state,
  onapprove,
  onopen,
  oncomment,
}: {
  title: string;
  summary: string;
  state: 'pending' | 'approved';
  onapprove: () => void;
  onopen?: () => void;
  oncomment: () => void;
} = $props();
</script>

<section class="appr" data-state={state} aria-label={title}>
  <p class="title"><Icon name="file-text" /> {title}</p>
  <p class="summary">{summary}</p>
  {#if state === 'pending'}
    <div class="actions">
      <Button variant="primary" onclick={onapprove}>Approve</Button>
      {#if onopen}<Button onclick={onopen}>Open</Button>{/if}
      <Button onclick={oncomment}>Comment</Button>
    </div>
  {:else}
    <p class="done"><Icon name="check" /> Approved</p>
  {/if}
</section>

<style>
  .appr {
    display: grid;
    gap: var(--space-3);
    margin-top: var(--space-3);
    padding: var(--space-4) var(--space-5);
    border-left: var(--accent-w) solid var(--yellow);
    background: var(--bg1);
  }

  .appr[data-state='approved'] {
    border-left-color: var(--green);
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--fg-bright);
  }

  .summary {
    color: var(--grey);
    white-space: pre-line;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
  }

  .done {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--green);
  }
</style>
