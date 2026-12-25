<script lang="ts">
import { workspace } from '../adapters/index.ts';
import type { FileNode } from '../adapters/workspace.ts';
import PanelSection from '../components/PanelSection.svelte';
import SidebarItem from '../components/SidebarItem.svelte';
import { fileIcon } from './source/file-icons.ts';

let { projectId, activeFile }: { projectId: string; activeFile?: string } = $props();

const files = $derived(workspace.files(projectId));
/** Folders the owner toggled; the rest open along the path of the file in view. */
let toggled = $state<Record<string, boolean>>({});
const isOpen = (path: string) => toggled[path] ?? activeFile?.startsWith(`${path}/`) === true;
const toggle = (path: string) => {
  toggled = { ...toggled, [path]: !isOpen(path) };
};
const href = (path: string) => `/p/${projectId}/t/source?file=${encodeURIComponent(path)}`;
</script>

{#snippet level(nodes: FileNode[])}
  {#each nodes as node (node.path)}
    {#if node.children}
      <SidebarItem icon="folder" expanded={isOpen(node.path)} onclick={() => toggle(node.path)}>{node.name}</SidebarItem>
      {#if isOpen(node.path)}<div class="nest">{@render level(node.children)}</div>{/if}
    {:else}
      <SidebarItem icon={fileIcon(node.path).icon} iconColor={fileIcon(node.path).color} href={href(node.path)} active={activeFile === node.path}>{node.name}</SidebarItem>
    {/if}
  {/each}
{/snippet}

<nav class="files" aria-label="Files">
  <PanelSection title="Files">{@render level(files)}</PanelSection>
</nav>

<style>
  .files {
    padding-bottom: var(--space-6);
  }

  /* A folder's contents hang off a guide line under its icon. */
  .nest {
    margin-left: calc(var(--space-6) + 8px);
    border-left: 1px solid var(--bg3);
  }
</style>
