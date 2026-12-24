<script lang="ts">
import Avatar from './Avatar.svelte';

let {
  agent,
  src = null,
  onclick,
}: {
  agent: string;
  src?: string | null;
  onclick?: () => void;
} = $props();
</script>

{#if onclick}
  <button type="button" class="mention no-hit" title={agent} {onclick}>
    <Avatar name={agent} {src} size={14} />
    <span class="name">{agent}</span>
  </button>
{:else}
  <span class="mention" title={agent}>
    <Avatar name={agent} {src} size={14} />
    <span class="name">{agent}</span>
  </span>
{/if}

<style>
  .mention {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    max-width: 100%;
    padding: 0 5px 0 var(--space-1);
    border: 1px solid var(--border-mention);
    background: var(--bg-purple);
    color: var(--fg-bright);
    font: inherit;
    line-height: 18px;
    vertical-align: 1px;
  }

  button.mention {
    cursor: pointer;
  }

  button.mention:hover {
    background: var(--purple);
    color: var(--bg-dim);
  }

  .name {
    max-width: 16ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
