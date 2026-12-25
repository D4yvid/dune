<script lang="ts">
import FileChips from './FileChips.svelte';
import Icon from './Icon.svelte';

let {
  placeholder,
  onsend,
  busy = false,
}: {
  placeholder: string;
  /** The trimmed text and any attached files. */
  onsend: (body: string, files: File[]) => void;
  busy?: boolean;
} = $props();

const id = $props.id();
let body = $state('');
let files = $state<File[]>([]);
let picker = $state<HTMLInputElement | null>(null);
const ready = $derived(body.trim() !== '' || files.length > 0);

function send() {
  if (busy || !ready) return;

  onsend(body.trim(), files);
  body = '';
  files = [];
}

function onkeydown(event: KeyboardEvent) {
  if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;

  event.preventDefault();
  send();
}

function onpick(event: Event & { currentTarget: HTMLInputElement }) {
  files = [...files, ...(event.currentTarget.files ?? [])];
  event.currentTarget.value = '';
}
</script>

<form
  class="composer"
  onsubmit={(event) => {
    event.preventDefault();
    send();
  }}
>
  <FileChips bind:files />
  <div class="row">
    <button type="button" class="composer-button" aria-label="Attach files" onclick={() => picker?.click()}>
      <Icon name="plus" />
    </button>
    <input class="visually-hidden" type="file" multiple tabindex="-1" bind:this={picker} onchange={onpick} />
    <label class="visually-hidden" for="{id}-body">Message</label>
    <textarea id="{id}-body" class="grow" rows="1" {placeholder} bind:value={body} {onkeydown}></textarea>
    {#if ready}
      <button class="composer-button" type="submit" aria-label="Send" disabled={busy}><Icon name="send" /></button>
    {/if}
  </div>
</form>

<style>
  .composer {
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

  .row textarea {
    flex: 1;
  }
</style>
