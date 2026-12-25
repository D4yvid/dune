<script lang="ts">
import type { Skill } from '../adapters/workspace.ts';
import Badge from '../components/Badge.svelte';

let { skills }: { skills: Skill[] } = $props();
</script>

<ul class="skills">
  {#each skills as skill (skill.name)}
    <li>
      <span class="name">{skill.name}</span>
      <Badge tone={skill.scope === 'project' ? 'warn' : 'default'}>{skill.scope}</Badge>
      <span class="what">{skill.description}</span>
    </li>
  {/each}
</ul>

<style>
  .skills {
    margin: 0;
    padding: var(--space-5) 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-4);
    padding: var(--space-3) var(--space-7);
  }

  .name {
    color: var(--fg-bright);
  }

  .what {
    flex-basis: 100%;
    color: var(--grey);
    font-size: var(--text-small);
  }
</style>
