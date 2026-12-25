<script lang="ts">
import Icon from '../../components/Icon.svelte';
import type { Mentionable } from '../../components/mentionables.ts';
import StateGlyph from '../work/StateGlyph.svelte';
import { KIND_LABEL, STATE_LABEL } from '../work/work-tone.ts';
import CodeLines from './CodeLines.svelte';
import MachineSummary from './MachineSummary.svelte';
import {
  channelTail,
  codeOf,
  docOpening,
  machineOf,
  skillOf,
  stateOf,
  workItemOf,
} from './preview-data.ts';

/**
 * A small preview of what a mention cites, for its hover card: a symbol's or file's code, a
 * channel's last messages, a state machine's states (not its flow), a state's moves, a work
 * item's state, a doc's opening.
 */
let { projectId, mention }: { projectId: string; mention: Mentionable } = $props();

const kind = $derived(mention.kind);
const code = $derived(kind === 'symbol' || kind === 'file' ? codeOf(projectId, mention) : null);
const tail = $derived(kind === 'channel' ? channelTail(projectId, mention) : []);
const machine = $derived(kind === 'machine' ? machineOf(projectId, mention.id) : undefined);
const found = $derived(kind === 'state' ? stateOf(projectId, mention.id) : null);
const item = $derived(kind === 'work' ? workItemOf(projectId, mention.id) : undefined);
const skill = $derived(kind === 'skill' ? skillOf(projectId, mention.id) : undefined);
const opening = $derived(kind === 'doc' ? docOpening(projectId, mention.id) : '');

const time = (at: number) =>
  new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
</script>

<div class="preview">
  <header class="head">
    <span class="icon" style:color={mention.tone}><Icon name={mention.icon} /></span>
    <span class="title">{mention.label}</span>
    {#if mention.detail}<span class="detail">{mention.detail}</span>{/if}
  </header>

  {#if mention.kind === 'symbol' || mention.kind === 'file'}
    {#if code}<CodeLines {code} />{:else}<p class="none">No source to show.</p>{/if}
  {:else if mention.kind === 'channel'}
    {#each tail as line (line.at)}
      <p class="line"><b>{line.author}</b> <span class="text">{line.text}</span> <time>{time(line.at)}</time></p>
    {:else}
      <p class="none">No messages yet.</p>
    {/each}
  {:else if mention.kind === 'machine'}
    {#if machine}<MachineSummary {machine} />{/if}
  {:else if mention.kind === 'state'}
    {#if found}
      <p class="about">{found.state.description}</p>
      <p class="facts">
        {found.state.final ? (found.state.failure ? 'Final · failure' : 'Final') : 'In progress'} · in {found.machine.name}
      </p>
      {#if found.from.length}<p class="moves"><span>From</span> {found.from.join(', ')}</p>{/if}
      {#if found.to.length}<p class="moves"><span>To</span> {found.to.join(', ')}</p>{/if}
    {/if}
  {:else if mention.kind === 'work'}
    {#if item}
      <p class="about">{item.title}</p>
      <p class="facts"><StateGlyph state={item.state} />{STATE_LABEL[item.state]} · {KIND_LABEL[item.kind]}{item.assignee ? ` · ${item.assignee}` : ''}</p>
    {/if}
  {:else if mention.kind === 'doc'}
    <p class="about opening">{opening}</p>
  {:else if mention.kind === 'skill'}
    {#if skill}<p class="about">{skill.description}</p><p class="facts">{skill.scope} skill</p>{/if}
  {/if}

  {#if mention.href}<a class="open" href={mention.href}>Open <Icon name="chevron-right" /></a>{/if}
</div>

<style>
  .preview {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-3);
    width: 340px;
    max-width: calc(100vw - 16px);
    padding: var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
    font-size: var(--text-small);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    min-width: 0;
  }

  .icon {
    display: flex;
    flex: none;
  }

  .title {
    overflow: hidden;
    color: var(--fg-bright);
    font-size: var(--text);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail {
    flex: none;
    color: var(--grey);
  }

  p {
    margin: 0;
  }

  .about {
    color: var(--fg);
  }

  .opening {
    white-space: pre-line;
  }

  .facts,
  .moves {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    color: var(--grey);
  }

  .moves span {
    color: var(--fg);
  }

  .line {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .line b {
    color: var(--fg-bright);
    font-weight: 400;
  }

  .line time {
    color: var(--grey);
  }

  .none {
    color: var(--grey);
  }

  .open {
    display: inline-flex;
    align-items: center;
    justify-self: end;
    color: var(--purple);
    text-decoration: none;
  }
</style>
