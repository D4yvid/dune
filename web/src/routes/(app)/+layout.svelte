<script lang="ts">
import { onMount, type Snippet, tick, untrack } from 'svelte';
import { afterNavigate, beforeNavigate, goto, pushState } from '$app/navigation';
import { routeStack } from '#lib/navigation/route-stack.svelte.ts';
import { page } from '$app/state';
import { auth, conversations, setup, workspace } from '#lib/adapters/index.ts';
import { railActive } from '#lib/shell/active.ts';
import { backTarget } from '#lib/shell/back.ts';
import { navHistory } from '#lib/shell/nav-history.svelte.ts';
import AppShell from '#lib/shell/AppShell.svelte';
import { asideFor } from '#lib/project/aside.ts';
import DocInfoPanel from '#lib/project/DocInfoPanel.svelte';
import FileTreePanel from '#lib/project/FileTreePanel.svelte';
import WorkItemPanel from '#lib/project/work/WorkItemPanel.svelte';
import PeoplePanel from '#lib/project/PeoplePanel.svelte';
import ViewOptionsPanel from '#lib/project/ViewOptionsPanel.svelte';
import MachinePanel from '#lib/project/MachinePanel.svelte';
import WorktreesPanel from '#lib/project/WorktreesPanel.svelte';
import ProjectSidebar from '#lib/project/ProjectSidebar.svelte';
import ProjectSettingsNav from '#lib/project/settings/ProjectSettingsNav.svelte';
import AgentCardHost from '#lib/project/AgentCardHost.svelte';
import ConversationList from '#lib/shell/ConversationList.svelte';
import SettingsNav from '#lib/shell/SettingsNav.svelte';
import Rail from '#lib/shell/Rail.svelte';
import { viewport } from '#lib/shell/viewport.svelte.ts';

let { children }: { children: Snippet } = $props();

let ready = $state(false);

onMount(() => {
  if (!auth.signedIn()) {
    void goto('/login', { replaceState: true });

    return;
  }

  if (!setup.state().done) {
    void goto('/onboarding', { replaceState: true });

    return;
  }

  ready = true;

  const leaveChats = conversations.subscribe(() => revision++);
  const leaveWorkspace = workspace.subscribe(() => revision++);

  return () => {
    leaveChats();
    leaveWorkspace();
  };
});

let revision = $state(0);
/** Whether an in-app page is behind this one (false when the app opened here). */
let hasHistory = false;

/** Phones stack pushed pages: a still copy of the page being left goes under the next one. */
const stack = routeStack();

beforeNavigate(() => {
  if (!viewport.narrow) return stack.keep(null);

  const side = document.querySelector('[data-live="aside"]');
  const main = document.querySelector('[data-live="page"]');

  stack.keep(side ?? main, side ? main : null);
});

// The side column's shallow history entry: back or forward on the same page closes or opens it.
let seenHref = '';

$effect(() => {
  const href = page.url.href;
  const open = page.state.drawer === true;

  untrack(() => {
    if (href === seenHref) {
      if (open) stack.openAside();
      else stack.closeAside();
    }

    seenHref = href;
  });
});

afterNavigate((navigation) => {
  const { from, type, to } = navigation;

  if (from) hasHistory = true;

  stack.arrive(page.data.pushed === true, type, 'delta' in navigation ? navigation.delta : -1);

  // Once the page has drawn, its heading names it in the back menu.
  void tick().then(() => {
    const path = to?.url.pathname ?? location.pathname;
    const heading = document.querySelector('main h1, [role="main"] h1')?.textContent?.trim();

    navHistory.track(type, path, heading || path);
  });
});

function back() {
  const target = backTarget(hasHistory, page.route.id, page.params);

  if (target === 'history') history.back();
  else void goto(target, { replaceState: true });
}
/** An open menu, select, popover or dialog takes Escape for itself. */
const OVERLAY =
  '[data-popover-content], [data-menu-content], [data-select-content], [data-dialog-content]';
const typing = (target: EventTarget | null) =>
  target instanceof HTMLElement &&
  (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));

// On wide screens Escape leaves the open view for the project's overview (phones pop their level).
$effect(() => {
  const onKeyDown = (event: KeyboardEvent) => {
    const id = page.params.project;
    const inView =
      id &&
      page.route.id !== '/(app)/p/[project]' &&
      page.route.id?.startsWith('/(app)/p/[project]/');

    if (event.key !== 'Escape' || viewport.narrow || !inView || event.defaultPrevented) return;

    if (typing(event.target) || document.querySelector(OVERLAY)) return;

    void goto(`/p/${id}`);
  };

  window.addEventListener('keydown', onKeyDown);

  return () => window.removeEventListener('keydown', onKeyDown);
});

/** On phones the side column opens as a drawer, named on its top bar; a shallow history entry lets back close it. */
const ASIDE_TITLES: Record<string, string> = {
  people: 'Team & machines',
  files: 'Files',
  worktrees: 'Worktrees',
  'work-item': 'Details',
  machine: 'Machine',
  'doc-info': 'Document',
  'view-options': 'View options',
};

const chats = $derived.by(() => {
  void revision;

  return conversations.list();
});
const railProjects = $derived.by(() => {
  void revision;

  return workspace.projects();
});
// Home itself is a new chat: its start page, so New chat is the one selected.
const HOME_PAGES: Record<string, string> = {
  '/(app)': 'new',
  '/(app)/new-chat': 'new',
  '/(app)/inbox': 'inbox',
};
const chatId = $derived(HOME_PAGES[page.route.id ?? ''] ?? page.params.id ?? null);
const inboxCount = $derived.by(() => {
  void revision;

  return workspace.inbox().length;
});

const active = $derived(railActive(page.route.id, page.params));
/** The open project, when the route is inside a known one. */
const projectId = $derived.by(() => {
  const id = page.params.project;

  return id && workspace.project(id) ? id : null;
});
/** The right column follows the page: people in chats, files in source, and so on. */
const rightPanel = $derived.by(() => {
  const panel = asideFor(page.route.id, page.params);
  const doc =
    panel === 'doc-info' && projectId
      ? workspace.docs(projectId).find((d) => d.id === page.params.doc)
      : null;

  // The log book is a timeline of its own: no document column beside it.
  if (doc?.kind === 'logbook') return null;

  // The machine list has no side column; an open machine (`?m=`) does.
  return panel === 'machine' && !page.url.searchParams.get('m') ? null : panel;
});
</script>

{#snippet aside()}
  {#if projectId && rightPanel === 'people'}
    <PeoplePanel {projectId} threadId={page.params.thread} />
  {:else if projectId && rightPanel === 'files'}
    <FileTreePanel {projectId} activeFile={page.url.searchParams.get('file') ?? 'README.md'} />
  {:else if projectId && rightPanel === 'worktrees'}
    <WorktreesPanel {projectId} />
  {:else if projectId && rightPanel === 'work-item' && page.params.item}
    <WorkItemPanel {projectId} itemId={page.params.item} />
  {:else if projectId && rightPanel === 'machine'}
    <MachinePanel {projectId} />
  {:else if projectId && rightPanel === 'doc-info' && page.params.doc}
    <DocInfoPanel {projectId} docId={page.params.doc} rev={page.url.searchParams.get('rev') ?? undefined} />
  {:else if rightPanel === 'view-options' && page.params.view}
    <ViewOptionsPanel viewId={page.params.view} />
  {/if}
{/snippet}

{#if ready}
  <AppShell
    narrow={viewport.narrow}
    pushed={page.data.pushed === true}
    onback={back}
    aside={projectId && rightPanel ? aside : undefined}
    asideTitle={ASIDE_TITLES[rightPanel ?? ''] ?? 'Details'}
    ondrawer={(open) => {
      if (!open) return history.back();

      stack.openAside();
      pushState('', { drawer: true });
    }}
    levels={stack.levels}
  >
    {#snippet rail()}
      <Rail projects={railProjects} {active} />
    {/snippet}
    {#snippet sidebar()}
      {#if active === 'home'}
        <ConversationList conversations={chats} activeId={chatId} now={Date.now()} inbox={inboxCount} />
      {:else if active === 'settings'}
        <SettingsNav activePath={page.url.pathname} />
      {:else if projectId && page.route.id?.startsWith('/(app)/p/[project]/settings')}
        <ProjectSettingsNav {projectId} activePath={page.url.pathname} />
      {:else if projectId}
        <ProjectSidebar {projectId} activePath={page.url.pathname} />
      {:else}
        <p class="none">Nothing here yet.</p>
      {/if}
    {/snippet}
    {@render children()}
  </AppShell>
  {#if projectId}<AgentCardHost {projectId} />{/if}
{/if}

<style>
  .none {
    padding: var(--space-5);
    color: var(--grey-dim);
  }
</style>
