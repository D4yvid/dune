import { onMount } from 'svelte';
import { workItems } from '../../adapters/index.ts';

/** A counter that ticks on every work item change, for deriveds to read. */
export function workVersion() {
  let version = $state(0);
  onMount(() => workItems.subscribe(() => version++));

  return {
    get value() {
      return version;
    },
  };
}
