<script lang="ts">
import ServerIcon from '../components/ServerIcon.svelte';
import type { Project } from '../proto/Project.ts';

let {
  projects,
  active,
}: {
  projects: Project[];
  /** 'home', 'settings', a project id, or null when nothing in the rail is open. */
  active: string | null;
} = $props();
</script>

<nav class="rail" aria-label="Servers">
  <ServerIcon label="Home" variant="home" href="/" active={active === 'home'} />
  <span class="sep" aria-hidden="true"></span>
  <div class="projects">
    {#each projects as project (project.id)}
      <ServerIcon
        label={project.name}
        href="/p/{project.id}"
        pending={project.pending_for_owner}
        working={project.agents_working > 0}
        active={active === project.id}
      />
    {/each}
  </div>
  <span class="sep" aria-hidden="true"></span>
  <ServerIcon label="New project" variant="add" href="/new" active={active === 'new'} />
  <div class="bottom">
    <ServerIcon label="Settings" variant="settings" href="/settings" active={active === 'settings'} />
  </div>
</nav>

<style>
  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
    width: var(--rail-w);
    height: 100%;
    padding: var(--space-4) 0;
    padding-top: calc(var(--space-4) + var(--pwa-safe-top, 0px));
    border-right: 1px solid var(--bg3);
    background: var(--bg-rail);
  }

  /* Projects scroll between the separators when there are many. */
  .projects {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
    min-height: 0;
    padding: var(--space-2) 0;
    overflow-y: auto;
    scrollbar-width: none;
  }

  .sep {
    flex: none;
    width: 32px;
    height: 2px;
    background: var(--bg3);
  }

  .bottom {
    margin-top: auto;
    padding-bottom: var(--pwa-safe-bottom, 0px);
  }
</style>
