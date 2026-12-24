<script lang="ts">
import Badge from '../../components/Badge.svelte';
import Button from '../../components/Button.svelte';
import Icon from '../../components/Icon.svelte';
import Mention from '../../components/Mention.svelte';
import type { TextSize } from '../../components/text-size.ts';
import KitSection from '../KitSection.svelte';

const sizes: TextSize[] = ['default', 'small', 'tiny'];
</script>

<KitSection title="Text size override">
  {#each sizes as size (size)}
    <div class="row">
      <span class="label">{size}</span>
      <Button variant="primary" {size}>Approve</Button>
      <Button {size}>Open</Button>
      <Badge tone="warn" {size}>plan</Badge>
      <Badge tone="red" {size}>3</Badge>
      <span class="text-{size}">text with <Mention agent="Tony" {size} /> inside</span>
      <Icon name="server" {size} />
    </div>
  {/each}
</KitSection>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-4);
  }

  .row + .row {
    margin-top: var(--space-5);
  }

  .label {
    width: 8ch;
    font-size: var(--text-tiny);
    color: var(--grey-dim);
  }
</style>
