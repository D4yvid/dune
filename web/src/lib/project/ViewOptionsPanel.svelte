<script lang="ts">
import { workspace } from '../adapters/index.ts';
import SectionHeader from '../components/SectionHeader.svelte';
import { liveWorkspace } from './live.svelte.ts';

let { viewId }: { viewId: string } = $props();

const live = liveWorkspace();
const options = $derived.by(() => {
  void live.revision;

  return workspace.viewOptions(viewId);
});
</script>

<section class="options" aria-label="View options">
  <SectionHeader>VIEW OPTIONS</SectionHeader>
  {#each options as option (option.id)}
    <label class="option side-card">
      <span class="label">{option.label}</span>
      {#if option.kind === 'toggle'}
        <input
          type="checkbox"
          role="switch"
          checked={option.value}
          onchange={(event) => workspace.setViewOption(viewId, option.id, event.currentTarget.checked)}
        />
      {:else}
        <select value={option.value} onchange={(event) => workspace.setViewOption(viewId, option.id, event.currentTarget.value)}>
          {#each option.choices as choice (choice)}<option value={choice}>{choice}</option>{/each}
        </select>
      {/if}
    </label>
  {:else}
    <p class="none">This view has no options.</p>
  {/each}
</section>

<style>
  .options {
    padding-bottom: var(--space-6);
  }

  .option {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    cursor: pointer;
  }

  .label {
    flex: 1;
    color: var(--fg);
  }

  input {
    accent-color: var(--purple);
  }

  /* Inputs stay at 16px or more, so phones do not zoom on focus. */
  select {
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    color: var(--fg);
    font: inherit;
    font-size: var(--text);
  }

  .none {
    padding: var(--space-2) var(--space-6);
    color: var(--grey-dim);
  }
</style>
