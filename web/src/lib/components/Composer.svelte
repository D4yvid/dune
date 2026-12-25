<script lang="ts">
import { tick } from 'svelte';
import AttachMenu from './AttachMenu.svelte';
import Avatar from './Avatar.svelte';
import FileChips from './FileChips.svelte';
import Icon from './Icon.svelte';
import { KIND_TITLE, type Mentionable, searchMentionables } from './mentionables.ts';
import {
  caretToEnd,
  insertChip,
  insertText,
  queryAt,
  type RichQuery,
  serialize,
} from './rich-text.ts';

/**
 * The one text box for everything written in markdown (chat, comments, replies): Enter sends,
 * Shift+Enter breaks the line, + attaches a picture or files, and `@` cites anything in the project,
 * shown as a chip in the field and sent as its token.
 */
let {
  placeholder,
  mentionables = [],
  busy = false,
  onsend,
}: {
  placeholder: string;
  /** What `@` can cite; empty turns the picker off. */
  mentionables?: Mentionable[];
  busy?: boolean;
  /** The trimmed markdown, mentions written as tokens (`@Tony`, `@work:CLUB-28`), and any files. */
  onsend: (text: string, files: File[]) => void;
} = $props();

const id = $props.id();
let body = $state('');
let files = $state<File[]>([]);
let query = $state<RichQuery | null>(null);
let chosen = $state(0);
let dismissed = $state(false);
let field = $state<HTMLDivElement | null>(null);

const options = $derived(query && !dismissed ? searchMentionables(mentionables, query.query) : []);
const open = $derived(options.length > 0);
const ready = $derived(body.trim() !== '' || files.length > 0);

/** Focuses the field, optionally putting a prefix before the draft (Comment on an approval). */
export function focus(prefill?: string) {
  if (!field) return;

  if (prefill !== undefined && !body.startsWith(prefill)) {
    field.prepend(prefill);
    body = serialize(field);
  }

  field.focus();
  caretToEnd(field);
}

function track() {
  if (!field) return;

  body = serialize(field);
  query = queryAt(field);
  dismissed = false;
  chosen = 0;
}

/** Keys the open list handles itself; any other key may have moved the caret. */
const LIST_KEYS = new Set(['ArrowUp', 'ArrowDown', 'Enter', 'Tab', 'Escape']);

function onkeyup(event: KeyboardEvent) {
  if (!LIST_KEYS.has(event.key)) track();
}

function insert(mention: Mentionable) {
  if (!query || !field) return;

  insertChip(query, mention);
  track();
}

function write(text: string) {
  if (!field) return;

  insertText(field, text);
  track();
}

function send() {
  if (busy || !ready) return;

  onsend(body.trim(), files);
  field?.replaceChildren();
  body = '';
  query = null;
  files = [];
}

function pick(event: KeyboardEvent): boolean {
  const moves: Record<string, number> = { ArrowDown: 1, ArrowUp: -1 };
  const move = moves[event.key];

  if (move !== undefined) chosen = (chosen + move + options.length) % options.length;
  else if (event.key === 'Escape') dismissed = true;
  else if (event.key === 'Enter' || event.key === 'Tab') {
    const mention = options[chosen];

    if (mention) insert(mention);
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

  if (event.key !== 'Enter') return;

  event.preventDefault();

  if (event.shiftKey) write('\n');
  else send();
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
    <ul class="options" id="{id}-list" role="listbox" aria-label="Mention">
      {#each options as mention, i (`${mention.kind}:${mention.id}`)}
        {#if mention.kind !== options[i - 1]?.kind}<li class="group" role="presentation">{KIND_TITLE[mention.kind]}</li>{/if}
        <!-- The field keeps focus (aria-activedescendant); a click still picks. -->
        <li
          id="{id}-{i}"
          role="option"
          aria-selected={i === chosen}
          aria-label={mention.label}
          onpointerdown={(event) => {
            event.preventDefault();
            insert(mention);
          }}
        >
          <span class="lead" aria-hidden="true">
            {#if mention.kind === 'agent'}<Avatar name={mention.label} src={mention.picture ?? null} size={18} />{:else}<Icon
                name={mention.icon}
              />{/if}
          </span>
          <span class="label">{mention.label}</span>
          {#if mention.detail}<span class="detail">{mention.detail}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
  <FileChips bind:files />
  <div class="row">
    <AttachMenu onfiles={(picked) => (files = [...files, ...picked])} />
    <span class="visually-hidden" id="{id}-label">Message</span>
    <div
      id="{id}-body"
      class="body rich"
      contenteditable="true"
      role="textbox"
      tabindex="0"
      aria-multiline="true"
      aria-labelledby="{id}-label"
      aria-controls="{id}-list"
      aria-autocomplete="list"
      aria-activedescendant={open ? `${id}-${chosen}` : undefined}
      aria-placeholder={placeholder}
      data-empty={body === ''}
      bind:this={field}
      oninput={track}
      onclick={track}
      {onkeyup}
      {onkeydown}
      onpaste={(event) => {
        event.preventDefault();
        write(event.clipboardData?.getData('text/plain') ?? '');
      }}
    ></div>
    {#if ready}
      <button class="composer-button" type="submit" aria-label="Send" disabled={busy}><Icon name="send" /></button>
    {/if}
  </div>
</form>

<style>
  .composer {
    position: relative;
    display: grid;
    gap: var(--space-3);
    width: 100%;
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--bg3);
    background: var(--bg1);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  /* Grows with its text up to four lines, then scrolls; chips sit inline and go as one piece. */
  .rich {
    flex: 1;
    min-width: 0;
    min-height: 1lh;
    max-height: 4lh;
    overflow-y: auto;
    color: var(--fg-bright);
    font-size: var(--text);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    outline: none;
    cursor: text;
  }

  .rich[data-empty='true']::before {
    color: var(--grey-dim);
    content: attr(aria-placeholder);
    pointer-events: none;
  }

  .rich :global(.mention-ref) {
    cursor: default;
  }

  .options {
    position: absolute;
    bottom: 100%;
    left: 0;
    z-index: 2;
    width: min(420px, 100%);
    max-height: 320px;
    margin: 0 0 var(--space-2);
    padding: var(--space-2) 0;
    overflow-y: auto;
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    list-style: none;
  }

  .group {
    padding: var(--space-3) var(--space-5) var(--space-2);
    color: var(--grey);
    text-transform: uppercase;
  }

  [role='option'] {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-height: 32px;
    padding: 0 var(--space-5);
    cursor: pointer;
  }

  [role='option'][aria-selected='true'] {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .lead {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 18px;
  }

  .label {
    flex: none;
  }

  .detail {
    min-width: 0;
    overflow: hidden;
    color: var(--grey);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
