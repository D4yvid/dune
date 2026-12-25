<script lang="ts">
import Mention from '../../components/Mention.svelte';
import KitSection from '../KitSection.svelte';

let picked = $state('');
</script>

<KitSection title="Mention">
  <p class="body">
    New task from you: <span class="b">WA login flow</span>.
    <Mention agent="CEO" onclick={() => (picked = 'CEO')} /> explain value,
    <Mention agent="CTO" onclick={() => (picked = 'CTO')} /> risks,
    <Mention agent="Tony" onclick={() => (picked = 'Tony')} /> map the login classes.
  </p>
  <p class="body">
    Static: <Mention agent="Pearl" /> · long name: <Mention agent="Bartholomew-the-reverse-engineer" />
  </p>
  <p class="note">picked: {picked || '—'}</p>
</KitSection>

<style>
  .body + .body {
    margin-top: var(--space-4);
  }

  .b {
    color: var(--fg-bright);
  }

  .note {
    margin-top: var(--space-4);
    font-size: var(--text-tiny);
    color: var(--grey-dim);
  }
</style>
