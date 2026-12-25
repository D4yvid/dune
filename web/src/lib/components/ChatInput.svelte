<script lang="ts">
import Icon from './Icon.svelte';

type Agent = { id: string; name: string; logo: string };

let {
  placeholder,
  agents,
  agent = $bindable(),
  onsend,
  busy = false,
}: {
  placeholder: string;
  agents: Agent[];
  agent: string;
  onsend: (body: string, agent: string) => void;
  busy?: boolean;
} = $props();

const id = $props.id();
let body = $state('');
const current = $derived(agents.find((a) => a.id === agent) ?? agents[0]);

function send() {
  const text = body.trim();

  if (busy || text === '') return;

  onsend(text, current?.id ?? agent);
  body = '';
}

function onkeydown(event: KeyboardEvent) {
  if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;

  event.preventDefault();
  send();
}
</script>

<form
  class="composer"
  onsubmit={(event) => {
    event.preventDefault();
    send();
  }}
>
  <label class="visually-hidden" for="{id}-body">Message</label>
  <textarea id="{id}-body" class="body" rows="1" {placeholder} bind:value={body} {onkeydown}></textarea>
  <div class="bar">
    {#if agents.length > 1}
      <label class="agent">
        {#if current}<img src={current.logo} alt="" width="16" height="16" />{/if}
        <span class="visually-hidden">Agent</span>
        <select bind:value={agent} aria-label="Agent">
          {#each agents as option (option.id)}
            <option value={option.id}>{option.name}</option>
          {/each}
        </select>
      </label>
    {:else if current}
      <span class="agent"><img src={current.logo} alt="" width="16" height="16" /> {current.name}</span>
    {/if}
    <button class="send" type="submit" aria-label="Send" disabled={busy}>
      <Icon name="send" />
    </button>
  </div>
</form>

<style>
  .composer {
    display: grid;
    gap: var(--space-4);
    width: 100%;
    padding: var(--space-5);
    border: 1px solid var(--bg3);
    border-left: var(--accent-w) solid var(--purple);
    background: var(--bg0);
  }

  .body {
    field-sizing: content;
    min-height: 1lh;
    max-height: 8lh;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--fg-bright);
    font: inherit;
    font-size: var(--text);
    resize: none;
  }

  .body::placeholder {
    color: var(--grey-dim);
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
  }

  .agent {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    color: var(--grey);
    font-size: var(--text-small);
  }

  /* Inputs stay at 16px or more, so phones do not zoom on focus. */
  .agent select {
    border: 0;
    background: transparent;
    color: var(--fg);
    font: inherit;
    font-size: var(--text);
  }

  .send {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border: 0;
    background: var(--bg-purple);
    color: var(--fg-bright);
    cursor: pointer;
  }

  .send:disabled {
    background: var(--bg1);
    color: var(--grey-dim);
    cursor: default;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
