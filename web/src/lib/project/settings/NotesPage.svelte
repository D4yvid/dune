<script lang="ts">
import { onMount } from 'svelte';
import { agentNotes, workspace } from '../../adapters/index.ts';
import type { AgentNote, NoteKind } from '../../adapters/agent-notes.ts';
import Button from '../../components/Button.svelte';
import Icon from '../../components/Icon.svelte';
import Select from '../../components/Select.svelte';

/**
 * An agent's memories (lessons it learned) or instructions (what it was told), with the
 * project's own and those for every project: read, filter, edit, delete and add.
 */
let { projectId, agent, kind }: { projectId: string; agent: string; kind: NoteKind } = $props();

let revision = $state(0);

onMount(() => agentNotes.subscribe(() => revision++));

const NOUN = $derived(kind === 'memory' ? 'memory' : 'instruction');
const project = $derived(workspace.project(projectId)?.name ?? projectId);
let scope = $state('here');
let draft = $state('');
let draftScope = $state('project');
let editing = $state<string | null>(null);
let edited = $state('');

const notes = $derived.by(() => {
  void revision;

  return agentNotes
    .list(agent, kind)
    .filter((n) =>
      scope === 'all'
        ? true
        : scope === 'global'
          ? n.projectId === null
          : n.projectId === projectId || n.projectId === null,
    );
});
const where = (n: AgentNote) =>
  n.projectId === null ? 'Every project' : (workspace.project(n.projectId)?.name ?? n.projectId);
const day = (at: number) => new Date(at).toLocaleDateString([], { day: 'numeric', month: 'short' });

const add = () => {
  if (draft.trim() === '') return;

  agentNotes.add({
    agent,
    kind,
    projectId: draftScope === 'project' ? projectId : null,
    text: draft.trim(),
  });

  draft = '';
};

const save = (id: string) => {
  if (edited.trim()) agentNotes.edit(id, edited.trim());

  editing = null;
};
</script>

<div class="bar">
  <Select
    label="Show"
    hideLabel
    icon="filter"
    options={[
      { value: 'here', label: `${project} and every project` },
      { value: 'global', label: 'Every project only' },
      { value: 'all', label: 'All projects' },
    ]}
    bind:value={scope}
  />
</div>

<ul class="notes">
  {#each notes as note (note.id)}
    <li class="note">
      {#if editing === note.id}
        <textarea class="text-field" aria-label="Edit this {NOUN}" bind:value={edited} rows="3"></textarea>
        <div class="actions">
          <Button onclick={() => (editing = null)}>Cancel</Button>
          <Button variant="primary" onclick={() => save(note.id)}>Save</Button>
        </div>
      {:else}
        <p class="text">{note.text}</p>
        <div class="meta">
          <span>{where(note)} · {day(note.at)}</span>
          <span class="actions">
            <Button onclick={() => ((editing = note.id), (edited = note.text))}><Icon name="pencil" />Edit</Button>
            <Button variant="danger" onclick={() => agentNotes.remove(note.id)}><Icon name="trash" />Delete</Button>
          </span>
        </div>
      {/if}
    </li>
  {:else}
    <li class="none">No {NOUN === 'memory' ? 'memories' : 'instructions'} here yet.</li>
  {/each}
</ul>

<form
  class="new"
  onsubmit={(e) => {
    e.preventDefault();
    add();
  }}
>
  <textarea class="text-field" aria-label="New {NOUN}" placeholder={kind === 'memory' ? 'Something it should remember' : 'Something it should always do'} bind:value={draft} rows="3"></textarea>
  <div class="actions">
    <Select
      label="For"
      hideLabel
      options={[
        { value: 'project', label: `For ${project}` },
        { value: 'global', label: 'For every project' },
      ]}
      bind:value={draftScope}
    />
    <Button type="submit" variant="primary" disabled={draft.trim() === ''}><Icon name="plus" />Add {NOUN}</Button>
  </div>
</form>

<style>
  .bar {
    display: flex;
    justify-content: flex-end;
    margin-bottom: var(--space-4);
  }

  .notes {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .note {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-5) 0;
    border-bottom: 1px solid var(--bg2);
  }

  .text {
    margin: 0;
    color: var(--fg-bright);
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    color: var(--grey);
    font-size: var(--text-small);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-3);
  }

  .none {
    padding: var(--space-5) 0;
    color: var(--grey-dim);
  }

  .new {
    display: grid;
    gap: var(--space-3);
    margin-top: var(--space-7);
  }

  .text-field {
    width: 100%;
    padding: var(--space-4);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    color: var(--fg);
    font: inherit;
    font-size: max(16px, var(--text));
    resize: vertical;
  }
</style>
