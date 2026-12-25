<script lang="ts">
import { ContextMenu } from 'bits-ui';
import { workspace } from '../adapters/index.ts';
import Avatar from '../components/Avatar.svelte';
import Badge from '../components/Badge.svelte';
import Icon from '../components/Icon.svelte';
import SectionHeader from '../components/SectionHeader.svelte';
import SidebarItem from '../components/SidebarItem.svelte';
import DocFolderList from './DocFolderList.svelte';
import { docTree, folderOf } from './doc-tree.ts';
import { liveWorkspace, pendingIn } from './live.svelte.ts';
import { navHistory } from '../shell/nav-history.svelte.ts';
import { pageLook } from './page-icon.ts';
import { sidebarFolds } from './sidebar-folds.svelte.ts';
import { terminalsOf } from './terminal/sessions.svelte.ts';
import { CODEBASE, PROJECT } from './tools.ts';

let { projectId, activePath }: { projectId: string; activePath: string } = $props();

const live = liveWorkspace();
const TONES = {
  plan: 'warn',
  question: 'warn',
  deploy: 'red',
  permission: 'red',
  merge: 'blue',
} as const;

const data = $derived.by(() => {
  void live.revision;
  const threads = workspace.threads(projectId);

  return {
    project: workspace.project(projectId),
    inbox: workspace.inbox(projectId),
    chat: threads.find((t) => t.kind === 'direct'),
    channels: threads.filter((t) => t.parent === null && t.kind !== 'direct'),
    threads,
    views: workspace.views(projectId),
    docs: workspace.docs(projectId),
    skills: workspace.skills(projectId).length,
    closed: Object.fromEntries(threads.map((t) => [t.id, workspace.closedCount(t.id)])),
    pendingThreads: new Set(threads.filter((t) => pendingIn(t.id)).map((t) => t.id)),
    pendingDocs: new Set(
      workspace
        .docs(projectId)
        .filter((d) => d.approval && workspace.approvalState(d.approval) === 'pending')
        .map((d) => d.id),
    ),
  };
});
const base = $derived(`/p/${projectId}`);
const behind = $derived(navHistory.behind(projectId));
const openTerminals = $derived(terminalsOf(projectId).tabs.length);
/** Folders the owner opened or closed; the rest follow the open doc. */
let toggled = $state<Record<string, boolean>>({});
const activeFolders = $derived(
  new Set(data.docs.filter((d) => activePath === `${base}/d/${d.id}`).flatMap(folderOf)),
);
const isOpen = (path: string) => toggled[path] ?? activeFolders.has(path);
const toggle = (path: string) => {
  toggled = { ...toggled, [path]: !isOpen(path) };
};
</script>

<nav class="project" aria-label="Project">
  <header class="segment">
    <Avatar name={data.project?.name ?? projectId} src={data.project?.icon ?? null} size={22} />
    <span class="name">{data.project?.name ?? projectId}</span>
    <!-- Back stays in this project; a right click lists where the owner was, as a browser's does. -->
    <ContextMenu.Root>
      <ContextMenu.Trigger>
        {#snippet child({ props })}
          <button
            {...props}
            type="button"
            class="step"
            aria-label="Go back"
            title="Go back · right click for history"
            disabled={behind.length === 0}
            onclick={() => navHistory.back(projectId)}><Icon name="chevron-left" /></button
          >
        {/snippet}
      </ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content class="dune-menu">
          {#each behind as visit (visit.index)}
            <ContextMenu.Item class="dune-menu-item" onSelect={() => navHistory.go(visit)}>
              <Icon name={pageLook(visit.path).icon} /><span class="visit">{pageLook(visit.path).label ?? visit.label}</span>
            </ContextMenu.Item>
          {:else}
            <p class="no-history">Nothing behind in this project</p>
          {/each}
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
    <a
      class={['cog', { active: activePath === `${base}/settings` }]}
      href="{base}/settings"
      aria-label="Project settings"
      aria-current={activePath === `${base}/settings` ? 'page' : undefined}><Icon name="settings-cog" /></a
    >
  </header>
  {#if data.chat}
    <SidebarItem icon="message" href="{base}/c/{data.chat.id}" active={activePath === `${base}/c/${data.chat.id}`}>
      Chat
    </SidebarItem>
  {/if}
  <!-- Opening the project lands on its inbox (the overview), so Inbox is the one selected. -->
  <SidebarItem icon="inbox" href="{base}/inbox" active={activePath === `${base}/inbox` || activePath === base}>
    Inbox
    {#snippet badge()}{#if data.inbox.length > 0}<Badge tone="red">{data.inbox.length}</Badge>{/if}{/snippet}
  </SidebarItem>
  {#each data.inbox as item (item.id)}
    <a class="note" data-tone={TONES[item.kind]} href="/p/{item.project_id}/c/{item.thread_id}">
      <span class="sq"></span>{item.title}
    </a>
  {/each}

  <SectionHeader bind:open={() => sidebarFolds.isOpen('channels'), (open) => sidebarFolds.set('channels', open)}>CHANNELS</SectionHeader>
  {#if sidebarFolds.isOpen('channels')}
  {#each data.channels as channel (channel.id)}
    <SidebarItem icon="hash" href="{base}/c/{channel.id}" active={activePath === `${base}/c/${channel.id}`}>
      {channel.title}
    </SidebarItem>
    {#each data.threads.filter((t) => t.parent === channel.id) as thread, i (thread.id)}
      <SidebarItem
        sub
        last={!data.closed[channel.id] && i === data.threads.filter((t) => t.parent === channel.id).length - 1}
        href="{base}/c/{thread.id}" active={activePath === `${base}/c/${thread.id}`}>
        {thread.title}
        {#snippet badge()}{#if data.pendingThreads.has(thread.id)}<Badge tone="warn">plan</Badge>{/if}{/snippet}
      </SidebarItem>
    {/each}
    {#if data.closed[channel.id]}
      <p class="closed"><span class="tree-branch" data-last="true" aria-hidden="true"></span>{data.closed[channel.id]} closed</p>
    {/if}
  {/each}
  {/if}

  {#if data.views.length > 0}
    <SectionHeader bind:open={() => sidebarFolds.isOpen('views'), (open) => sidebarFolds.set('views', open)}>VIEWS</SectionHeader>
    {#if sidebarFolds.isOpen('views')}
    {#each data.views as view (view.id)}
      <SidebarItem icon={view.icon} href="{base}/v/{view.id}" active={activePath === `${base}/v/${view.id}`}>
        {view.title}
      </SidebarItem>
    {/each}
    {/if}
  {/if}

  {#if data.docs.length > 0}
    <SectionHeader href="{base}/d" bind:open={() => sidebarFolds.isOpen('docs'), (open) => sidebarFolds.set('docs', open)}>DOCS</SectionHeader>
    {#if sidebarFolds.isOpen('docs')}
      <DocFolderList folder={docTree(data.docs)} {base} {activePath} pending={data.pendingDocs} {isOpen} {toggle} />
    {/if}
  {/if}

  <SectionHeader bind:open={() => sidebarFolds.isOpen('codebase'), (open) => sidebarFolds.set('codebase', open)}>CODEBASE</SectionHeader>
  {#if sidebarFolds.isOpen('codebase')}
  {#each CODEBASE as tool (tool.id)}
    <SidebarItem icon={tool.icon} href="{base}/t/{tool.id}" active={activePath === `${base}/t/${tool.id}`}>
      {tool.label}
      {#snippet badge()}{#if tool.id === 'terminal' && openTerminals > 0}<Badge>{openTerminals}</Badge>{/if}{/snippet}
    </SidebarItem>
  {/each}
  {/if}

  <SectionHeader bind:open={() => sidebarFolds.isOpen('project'), (open) => sidebarFolds.set('project', open)}>PROJECT</SectionHeader>
  {#if sidebarFolds.isOpen('project')}
  {#each PROJECT as tool (tool.id)}
    <SidebarItem icon={tool.icon} href="{base}/t/{tool.id}" active={activePath === `${base}/t/${tool.id}`}>
      {tool.id === 'skills' ? `${tool.label} · ${data.skills}` : tool.label}
    </SidebarItem>
  {/each}
  {/if}
</nav>

<style>
  /* The project's own segment: logo, name and its settings, apart from the lists below. */
  .segment {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    height: var(--head-h);
    margin-bottom: var(--space-3);
    padding: 0 var(--space-3) 0 var(--space-6);
    border-bottom: 1px solid var(--bg3);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--fg-bright);
    font-weight: 700;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .step,
  .cog {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    color: var(--fg-bright);
  }

  .step {
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg-bright);
    cursor: pointer;
  }

  .visit {
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .no-history {
    padding: var(--space-3) var(--space-4);
    color: var(--grey);
  }

  .step:disabled {
    color: var(--grey);
    cursor: default;
  }

  .step:hover:not(:disabled),
  .cog:hover {
    background: var(--bg1);
    color: var(--fg-bright);
  }

  .cog.active {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .project {
    padding-bottom: var(--space-6);
  }

  .note {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: 2px var(--space-6) 2px 26px;
    overflow: hidden;
    color: var(--grey);
    font-size: var(--text-small);
    text-decoration: none;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .note:hover {
    background: var(--bg1);
    color: var(--fg);
  }

  .sq {
    flex: none;
    width: 6px;
    height: 6px;
    background: var(--yellow);
  }

  .note[data-tone='red'] .sq {
    background: var(--red);
  }

  .note[data-tone='blue'] .sq {
    background: var(--blue);
  }

  /* Matches a sub item: same size, indent and branch icon, only dimmer. */
  .closed {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    height: var(--item-height);
    padding: 0 var(--space-6);
    color: var(--grey-dim);
    font-size: var(--text);
  }
</style>
