<script lang="ts">
import { tick } from 'svelte';
import type { Agent } from '../proto/Agent.ts';
import type { MessagePart } from '../proto/MessagePart.ts';
import Avatar from './Avatar.svelte';
import FileChips from './FileChips.svelte';
import Icon from './Icon.svelte';
import { findQuery, matching, toParts } from './mentions.ts';

let {
  agents,
  placeholder,
  onsend,
}: { agents: Agent[]; placeholder: string; onsend: (parts: MessagePart[]) => void } = $props();

const id = $props.id();
let body = $state('');
let files = $state<File[]>([]);
let picker = $state<HTMLInputElement | null>(null);
let caret = $state(0);
let chosen = $state(0);
let dismissed = $state(false);
let field = $state<HTMLTextAreaElement | null>(null);

const query = $derived(findQuery(body, caret));
const options = $derived(query && !dismissed ? matching(agents, query.query) : []);
const open = $derived(options.length > 0);

/** Focuses the field, optionally replacing its text (Comment on an approval). */
export function focus(prefill?: string) {
  // A prefix goes before the draft, never over it.
  if (prefill !== undefined && !body.startsWith(prefill)) body = prefill + body;

  void tick().then(() => {
    field?.focus();
    field?.setSelectionRange(body.length, body.length);
    caret = body.length;
  });
}

function track() {
  caret = field?.selectionStart ?? body.length;
  dismissed = false;
  chosen = 0;
}

/** Keys the open list handles itself; any other key may have moved the caret. */
const LIST_KEYS = new Set(['ArrowUp', 'ArrowDown', 'Enter', 'Tab', 'Escape']);

function onkeyup(event: KeyboardEvent) {
  if (!LIST_KEYS.has(event.key)) track();
}

function insert(agent: Agent) {
  if (!query) return;

  const before = `${body.slice(0, query.start)}@${agent.name} `;
  body = before + body.slice(caret);
  focus();
  void tick().then(() => {
    field?.setSelectionRange(before.length, before.length);
    caret = before.length;
  });
}

function send() {
  const text = body.trim();

  if (text === '') return;

  onsend(toParts(text, agents));
  body = '';
  files = [];
}

function pick(event: KeyboardEvent): boolean {
  const moves: Record<string, number> = { ArrowDown: 1, ArrowUp: -1 };
  const move = moves[event.key];

  if (move !== undefined) chosen = (chosen + move + options.length) % options.length;
  else if (event.key === 'Escape') dismissed = true;
  else if (event.key === 'Enter' || event.key === 'Tab') {
    const agent = options[chosen];

    if (agent) insert(agent);
  } else return false;

  return true;
}

function onkeydown(event: KeyboardEvent) {
  if (event.isComposing) return;

  if (open && pick(event)) {
    event.preventDefault();
    event.stopPropagation();

    return;
  }

  if (event.key === 'Enter' && !event.shiftKey) {
    event.preventDefault();
    send();
  }
}
</script>

<form
  class="composer"
  onsubmit={(event) => {
    event.preventDefault();
    send();
  }}
>
  {#if open}
    <ul class="options" id="{id}-list" role="listbox" aria-label="Agents">
      {#each options as agent, i (agent.name)}
        <!-- The field keeps focus (aria-activedescendant); a click still picks. -->
        <li
          id="{id}-{i}"
          role="option"
          aria-selected={i === chosen}
          onpointerdown={(event) => {
            event.preventDefault();
            insert(agent);
          }}
        >
          <span aria-hidden="true"><Avatar name={agent.name} src={agent.picture} size={24} /></span>
          {agent.name}
        </li>
      {/each}
    </ul>
  {/if}
  <FileChips bind:files />
  <button type="button" class="composer-button" aria-label="Attach files" onclick={() => picker?.click()}>
    <Icon name="plus" />
  </button>
  <input
    class="visually-hidden"
    type="file"
    multiple
    tabindex="-1"
    bind:this={picker}
    onchange={(event) => {
      files = [...files, ...(event.currentTarget.files ?? [])];
      event.currentTarget.value = '';
    }}
  />
  <label class="visually-hidden" for="{id}-body">Message</label>
  <textarea
    id="{id}-body"
    class="body grow"
    rows="1"
    role="combobox"
    aria-expanded={open}
    aria-controls="{id}-list"
    aria-autocomplete="list"
    aria-activedescendant={open ? `${id}-${chosen}` : undefined}
    {placeholder}
    bind:value={body}
    bind:this={field}
    oninput={track}
    onclick={track}
    onselect={track}
    {onkeyup}
    {onkeydown}
  ></textarea>
  {#if body.trim() !== ''}
    <button class="composer-button" type="submit" aria-label="Send"><Icon name="send" /></button>
  {/if}
</form>

<style>
  .composer {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--bg3);
    background: var(--bg1);
  }

  .body {
    flex: 1;
  }

  .options {
    position: absolute;
    bottom: 100%;
    left: 0;
    z-index: 2;
    min-width: 200px;
    margin: 0 0 var(--space-2);
    padding: var(--space-2) 0;
    border: 1px solid var(--bg3);
    border-left: var(--accent-w) solid var(--purple);
    background: var(--bg-dim);
    list-style: none;
  }

  .options li {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-2) var(--space-5);
    color: var(--fg);
    cursor: pointer;
  }

  .options li[aria-selected='true'] {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }
</style>
