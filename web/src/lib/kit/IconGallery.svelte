<script lang="ts">
import Icon from '../components/Icon.svelte';
import { type IconName, iconPaths } from '../icons/paths.ts';

const isIconName = (key: string): key is IconName => key in iconPaths;
const names = Object.keys(iconPaths).filter(isIconName);
</script>

<ul class="grid">
  {#each names as name (name)}
    <li class="cell">
      <span class="glyphs"><Icon {name} /><Icon {name} size="large" /><Icon {name} size={48} /></span>
      <span class="name">{name}</span>
    </li>
  {/each}
</ul>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: var(--space-2);
    padding: 0;
    list-style: none;
  }

  .cell {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-2) var(--space-3);
    background: var(--bg-dim);
  }

  .glyphs {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    color: var(--fg-bright);
  }

  .name {
    font-size: var(--text-tiny);
    color: var(--grey);
  }
</style>
