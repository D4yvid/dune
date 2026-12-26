<script lang="ts">
import { replaceState } from '$app/navigation';
import { page } from '$app/state';
import { sourceFiles } from '../../adapters/index.ts';
import Icon from '../../components/Icon.svelte';
import PaneHeader from '../../components/PaneHeader.svelte';
import CodeView from './CodeView.svelte';
import { fileIcon } from './file-icons.ts';
import { languageFor } from './languages.ts';

let { projectId }: { projectId: string } = $props();

const path = $derived(page.url.searchParams.get('file') ?? 'README.md');
const text = $derived(sourceFiles.read(projectId, path));
const language = $derived(languageFor(path));
const name = $derived(path.split('/').at(-1) ?? path);
const folder = $derived(path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '');
const lines = $derived(
  text === undefined ? 0 : text.split('\n').length - (text.endsWith('\n') ? 1 : 0),
);

/** `#L12` → 12; the line follows the URL, and a click on a number moves both. */
let line = $derived(Number(/^#L(\d+)$/.exec(page.url.hash)?.[1]) || undefined);

const pick = (n: number) => {
  line = n;
  const url = new URL(page.url.href);
  url.hash = `L${n}`;
  replaceState(url, page.state);
};

const meta = $derived(
  [folder, language.label, `${lines} ${lines === 1 ? 'line' : 'lines'}`]
    .filter(Boolean)
    .join(' · '),
);
</script>

<PaneHeader icon={fileIcon(path).icon} iconColor={fileIcon(path).color} title={name} meta={text === undefined ? folder : meta}>
  {#snippet trailing()}
    <span class="mode" title="Read only for now"><Icon name="eye" /><span class="mode-label">Read only</span></span>
  {/snippet}
</PaneHeader>

{#if text === undefined}
  <p class="missing">{path} is not in this checkout.</p>
{:else}
  <CodeView {text} {path} {line} onlinepick={pick} />
{/if}

<style>
  .mode {
    display: inline-flex;
    align-items: center;
    gap: var(--icon-gap);
    color: var(--grey);
    white-space: nowrap;
  }

  /* On a phone the eye alone says it; its title still names it. */
  @media (max-width: 640px) {
    .mode-label {
      display: none;
    }
  }

  .missing {
    margin: 0;
    padding: var(--space-7);
    color: var(--grey);
  }
</style>
