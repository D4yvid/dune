<script lang="ts">
import Badge from '../../components/Badge.svelte';
import Button from '../../components/Button.svelte';
import KitSection from '../KitSection.svelte';

let clicks = $state(0);
</script>

<KitSection title="Button">
  <div class="row">
    <Button variant="primary" onclick={() => clicks++}>Approve</Button>
    <Button onclick={() => clicks++}>Open</Button>
    <Button onclick={() => clicks++}>Comment</Button>
    <Button variant="danger" onclick={() => clicks++}>Deny</Button>
    <Button disabled>Disabled</Button>
    <Button href="#kit-button">Link</Button>
    <span class="note">clicks: {clicks}</span>
  </div>
</KitSection>

<KitSection title="Badge">
  <div class="row">
    <Badge>7</Badge>
    <Badge tone="warn">plan</Badge>
    <Badge tone="warn">approve</Badge>
    <Badge tone="red">3</Badge>
  </div>
</KitSection>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-4);
  }

  .note {
    font-size: var(--text-tiny);
    color: var(--grey-dim);
  }
</style>
