<script lang="ts">
import Badge from '../components/Badge.svelte';
import SidebarItem from '../components/SidebarItem.svelte';
import { type DocFolder, folderLabel } from './doc-tree.ts';

let {
  folder,
  base,
  activePath,
  pending,
  isOpen,
  toggle,
}: {
  folder: DocFolder;
  /** The project's path, /p/<id>. */
  base: string;
  activePath: string;
  /** Docs waiting on the owner's approval. */
  pending: Set<string>;
  isOpen: (path: string) => boolean;
  toggle: (path: string) => void;
} = $props();
</script>

{#snippet level(node: DocFolder)}
  {#each node.folders as child (child.path)}
    <SidebarItem icon="folder" expanded={isOpen(child.path)} onclick={() => toggle(child.path)}>{folderLabel(child.name)}</SidebarItem>
    {#if isOpen(child.path)}
      <div class="nest">{@render level(child)}</div>
    {/if}
  {/each}
  {#each node.docs as doc (doc.id)}
    <SidebarItem icon={doc.icon} href="{base}/d/{doc.id}" active={activePath === `${base}/d/${doc.id}`}>
      {doc.title}
      {#snippet badge()}
        {#if pending.has(doc.id)}<Badge tone="warn">approve</Badge>{/if}
      {/snippet}
    </SidebarItem>
  {/each}
{/snippet}

{@render level(folder)}

<style>
  /* A folder's contents hang off a guide line under its icon. */
  .nest {
    margin-left: calc(var(--space-6) + 8px);
    border-left: 1px solid var(--bg3);
  }
</style>
