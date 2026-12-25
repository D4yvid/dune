<script lang="ts">
import { tick } from 'svelte';
import AttachMenu from './AttachMenu.svelte';
import FileChips from './FileChips.svelte';
import Icon from './Icon.svelte';
import MentionOptions from './MentionOptions.svelte';
import { searchMentionables } from './mention-search.ts';
import type { Mentionable } from './mentionables.ts';
import {
  caretAt,
  caretToEnd,
  chipTypedDirective,
  insertChip,
  insertRich,
  insertText,
  queryAt,
  type RichQuery,
  selectionText,
  serialize,
} from './rich-text.ts';
import {
  type DirectiveQuery,
  directiveOptions,
  directiveQueryAt,
  syntaxOf,
} from './directive-complete.ts';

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
/** A directive typed by hand, with its own completion (DESIGN §11.9). */
let directive = $state<DirectiveQuery | null>(null);
let chosen = $state(0);
let dismissed = $state(false);
let field = $state<HTMLDivElement | null>(null);

const options = $derived.by(() => {
  if (dismissed) return [];

  if (directive) return directiveOptions(directive, mentionables);

  return query ? searchMentionables(mentionables, query.query) : [];
});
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

  chipTypedDirective(field, mentionables);
  body = serialize(field);
  directive = directiveQueryAt(field);
  query = directive ? null : queryAt(field);
  dismissed = false;
  chosen = 0;
}

/** Keys the open list handles itself; any other key may have moved the caret. */
const LIST_KEYS = new Set(['ArrowUp', 'ArrowDown', 'Enter', 'Tab', 'Escape']);

function onkeyup(event: KeyboardEvent) {
  if (!LIST_KEYS.has(event.key)) track();
}

function insert(mention: Mentionable) {
  const at = directive ?? query;

  if (!at || !field) return;

  const written = syntaxOf(mention);

  if (written === undefined) insertChip(at, mention);
  else {
    at.node.replaceData(at.start, at.end - at.start, written);
    caretAt(at.node, at.start + written.length);
  }

  track();
}

/** Copies the selection with chips as their tokens, so pasting brings the mentions back. */
function copy(event: ClipboardEvent): boolean {
  const text = selectionText(document.getSelection());

  if (text === null || !event.clipboardData) return false;

  event.preventDefault();
  event.clipboardData.setData('text/plain', text);

  return true;
}

function paste(text: string) {
  if (!field) return;

  insertRich(field, text, mentionables);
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
    const mention = options[chosen]?.mention;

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
  {#if open}<MentionOptions listId="{id}-list" {options} {chosen} onpick={insert} />{/if}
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
      aria-activedescendant={open ? `${id}-list-${chosen}` : undefined}
      aria-placeholder={placeholder}
      data-empty={body.trim() === ''}
      bind:this={field}
      oninput={track}
      onclick={track}
      {onkeyup}
      {onkeydown}
      onpaste={(event) => {
        event.preventDefault();
        paste(event.clipboardData?.getData('text/plain') ?? '');
      }}
      oncopy={copy}
      oncut={(event) => {
        if (copy(event)) {
          document.getSelection()?.getRangeAt(0).deleteContents();
          track();
        }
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

  /* The field is the composer's text area: no ring of its own, even on Tab (which picks a mention). */
  .rich:focus-visible,
  :global(html[data-focus-ring]) .rich:focus-visible {
    outline: none;
  }

  .composer:focus-within {
    border-color: var(--purple);
  }

  /* Out of the flow, so the caret stays at the start of the line under it. */
  .rich[data-empty='true']::before {
    position: absolute;
    color: var(--grey-dim);
    content: attr(aria-placeholder);
    pointer-events: none;
  }

  .rich :global(.mention-ref) {
    cursor: default;
  }

</style>
