<script lang="ts">
import { Tabs } from 'bits-ui';
import Icon from '../components/Icon.svelte';
import { paneBack } from '../components/pane-back.ts';
import { onMount } from 'svelte';
import {
  closeTerminal,
  openTerminal,
  selectTerminal,
  terminalsOf,
} from './terminal/sessions.svelte.ts';
import TerminalTool from './TerminalTool.svelte';

/** Terminal tabs in the pane's top bar; each tab keeps its own shell while hidden. */
let { projectId }: { projectId: string } = $props();

const back = paneBack();
const terms = $derived(terminalsOf(projectId));
const active = $derived(terms.active);

onMount(() => {
  if (terminalsOf(projectId).tabs.length === 0) openTerminal(projectId);
});
const add = () => openTerminal(projectId);
const close = (id: string) => closeTerminal(projectId, id);
</script>

<Tabs.Root value={active} onValueChange={(v) => selectTerminal(projectId, v)} class="terminal-tabs">
  <div class="bar">
    {#if back?.show}
      <button type="button" class="back" aria-label="Back" onclick={back.back}><Icon name="chevron-left" /></button>
    {/if}
    <Tabs.List class="tab-list" aria-label="Terminals">
      {#each terms.tabs as tab (tab.id)}
        <span class="tab" data-active={active === tab.id}>
          <Tabs.Trigger value={tab.id} class="tab-trigger">
            <Icon name="terminal" />
            <span class="title">{tab.title}</span>
          </Tabs.Trigger>
          <button type="button" class="close" aria-label="Close {tab.title}" onclick={() => close(tab.id)}>
            <Icon name="close" />
          </button>
        </span>
      {/each}
    </Tabs.List>
    <button type="button" class="add" aria-label="New terminal" onclick={add}><Icon name="plus" /></button>
    <span class="where">/work/{projectId}</span>
  </div>

  {#each terms.tabs as tab (tab.id)}
    <!-- Every shell stays mounted (its scrollback lives in xterm); only the active one shows. -->
    <div class="tab-panel" role="tabpanel" aria-label={tab.title} hidden={active !== tab.id}>
      <TerminalTool {projectId} tabId={tab.id} />
    </div>
  {:else}
    <div class="none">
      <p>No terminal open.</p>
      <button type="button" class="open" onclick={add}><Icon name="plus" /> New terminal</button>
    </div>
  {/each}
</Tabs.Root>

<style>
  :global(.terminal-tabs) {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .bar {
    display: flex;
    flex: none;
    align-items: stretch;
    height: var(--head-h);
    border-bottom: 1px solid var(--bg3);
  }

  /* A phone's back, as in every pane header: a 44px target at the left edge. */
  .back {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    padding: 0;
    border: 0;
    border-right: 1px solid var(--bg3);
    background: none;
    color: var(--fg-bright);
  }

  :global(.tab-list) {
    display: flex;
    min-width: 0;
    overflow-x: auto;
  }

  .tab {
    display: flex;
    align-items: center;
    border-right: 1px solid var(--bg3);
    color: var(--grey);
  }

  .tab:hover {
    background: var(--bg1);
    color: var(--fg);
  }

  .tab[data-active='true'] {
    background: var(--bg-rail);
    color: var(--fg-bright);
  }

  :global(.tab-trigger) {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    height: 100%;
    padding: 0 var(--space-2) 0 var(--space-6);
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    white-space: nowrap;
    cursor: pointer;
  }

  /* Close shows on hover (and keyboard focus); it keeps its room so tabs never shift. */
  .close {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    margin-right: var(--space-3);
    padding: 0;
    border: 0;
    background: none;
    color: var(--grey);
    cursor: pointer;
    visibility: hidden;
  }

  .tab:hover .close,
  .close:focus-visible {
    visibility: visible;
  }

  .close:hover {
    background: var(--bg3);
    color: var(--fg-bright);
  }

  .add {
    display: grid;
    place-items: center;
    width: var(--head-h);
    padding: 0;
    border: 0;
    background: none;
    color: var(--grey);
    cursor: pointer;
  }

  .add:hover {
    background: var(--bg1);
    color: var(--fg-bright);
  }

  .where {
    align-self: center;
    margin-left: auto;
    padding: 0 var(--space-7);
    color: var(--grey-dim);
    white-space: nowrap;
  }

  @media (max-width: 640px) {
    .where {
      display: none;
    }
  }

  .tab-panel {
    flex: 1;
    min-height: 0;
  }

  .tab-panel[hidden] {
    display: none;
  }

  .none {
    display: grid;
    flex: 1;
    place-content: center;
    justify-items: center;
    gap: var(--space-4);
    color: var(--grey-dim);
  }

  .open {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    height: var(--field-height);
    padding: 0 var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg0);
    color: var(--fg);
    font: inherit;
    cursor: pointer;
  }
</style>
