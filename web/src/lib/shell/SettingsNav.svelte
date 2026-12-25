<script lang="ts">
import SectionHeader from '../components/SectionHeader.svelte';
import SidebarItem from '../components/SidebarItem.svelte';
import { SECTIONS } from '../settings/sections.ts';

let { activeId }: { activeId: string | null } = $props();
</script>

<nav class="nav" aria-label="Settings">
  <SectionHeader>Settings</SectionHeader>
  {#each SECTIONS as s (s.id)}
    <SidebarItem icon={s.icon} href="/settings/{s.id}" active={activeId === s.id}>{s.title}</SidebarItem>
  {/each}
</nav>

<style>
  .nav {
    display: grid;
    align-content: start;
    padding: var(--space-4) 0;
  }
</style>
