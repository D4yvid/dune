<script lang="ts">
import { workspace } from '../adapters/index.ts';
import Checkbox from '../components/Checkbox.svelte';
import SectionHeader from '../components/SectionHeader.svelte';
import Select from '../components/Select.svelte';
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
    <div class="option side-card">
      {#if option.kind === 'toggle'}
        <Checkbox
          label={option.label}
          showLabel
          checked={option.value}
          onchange={(checked) => workspace.setViewOption(viewId, option.id, checked)}
        />
      {:else}
        <span class="label">{option.label}</span>
        <Select
          label={option.label}
          hideLabel
          value={option.value}
          options={option.choices.map((c) => ({ value: c, label: c }))}
          onchange={(value) => workspace.setViewOption(viewId, option.id, value)}
        />
      {/if}
    </div>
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
  }

  .label {
    flex: 1;
    color: var(--fg);
  }



  .none {
    padding: var(--space-2) var(--space-6);
    color: var(--grey-dim);
  }
</style>
