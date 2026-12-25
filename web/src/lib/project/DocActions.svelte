<script lang="ts">
import { workspace } from '../adapters/index.ts';
import type { DocEntry } from '../adapters/workspace.ts';
import PanelSection from '../components/PanelSection.svelte';
import SidebarItem from '../components/SidebarItem.svelte';
import type { IconName } from '../icons/paths.ts';
import { liveWorkspace } from './live.svelte.ts';

/** What can be done with the doc in view: its own actions first (a machine's diagram), then the ones every doc has. */
let { projectId, doc }: { projectId: string; doc: DocEntry } = $props();

const live = liveWorkspace();
type Action = { icon: IconName; label: string; href?: string; run?: () => void };

let done = $state('');
const flash = (label: string) => {
  done = label;
  setTimeout(() => (done = ''), 1500);
};
const copy = (label: string, text: string) => {
  void navigator.clipboard?.writeText(text).then(() => flash(label));
};
const download = () => {
  const url = URL.createObjectURL(new Blob([doc.markdown], { type: 'text/markdown' }));
  const a = Object.assign(document.createElement('a'), { href: url, download: `${doc.id}.md` });
  a.click();
  URL.revokeObjectURL(url);
};

const own = $derived.by((): Action[] => {
  void live.revision;

  if (doc.kind === 'machine') {
    const m = workspace.stateMachines(projectId).find((x) => x.docId === doc.id);

    if (!m) return [];

    return [
      {
        icon: 'algorithm',
        label: 'Open diagram',
        href: `/p/${projectId}/t/state-machines?m=${encodeURIComponent(m.id)}`,
      },
      {
        icon: 'code',
        label: 'Go to code',
        href: `/p/${projectId}/t/source?file=${encodeURIComponent(m.file)}${m.line ? `#L${m.line}` : ''}`,
      },
    ];
  }

  if (doc.kind === 'logbook')
    return [{ icon: 'message', label: 'Open project chat', href: `/p/${projectId}` }];

  if (doc.approval && workspace.approvalState(doc.approval) === 'pending') {
    const id = doc.approval;

    return [{ icon: 'check', label: 'Approve plan', run: () => workspace.approve(id) }];
  }

  return [];
});

const common = $derived<Action[]>([
  { icon: 'copy', label: 'Copy markdown', run: () => copy('Copy markdown', doc.markdown) },
  {
    icon: 'link',
    label: 'Copy link',
    run: () => copy('Copy link', location.href.split('?')[0] ?? location.href),
  },
  { icon: 'download', label: 'Download .md', run: download },
]);
</script>

<PanelSection title="Actions">
  {#each [...own, ...common] as action (action.label)}
    <SidebarItem icon={done === action.label ? 'check' : action.icon} href={action.href} onclick={action.run}
      >{done === action.label ? 'Copied' : action.label}</SidebarItem
    >
  {/each}
</PanelSection>
