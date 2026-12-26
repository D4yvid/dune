<script lang="ts">
import Button from '../../components/Button.svelte';
import Icon from '../../components/Icon.svelte';

/** The last step of adding a machine: it is in dune, and where projects take it from. */
let { name }: { name: string } = $props();
</script>

<div class="done">
  <Icon name="check" size="large" />
  <p class="title">{name} is part of dune now</p>
  <p class="dim">Add it to a project from that project's settings, under Machines.</p>
  <Button href="/settings/machines">Done</Button>
</div>

<style>
  .done {
    display: grid;
    justify-items: center;
    gap: var(--space-4);
    margin: calc(2 * var(--space-7)) 0;
    color: var(--green);
    text-align: center;
  }
</style>
