<script lang="ts">
import { EditorView } from '@codemirror/view';
import { onMount, untrack } from 'svelte';
import { codeState, revealLine, target, targetLine } from './code-editor.ts';

let {
  text,
  path,
  line,
  onlinepick,
}: {
  text: string;
  path: string;
  /** The line to light and scroll to (`#L12`). */
  line?: number;
  /** A click on a line number. */
  onlinepick?: (line: number) => void;
} = $props();

let host: HTMLDivElement;
let view = $state.raw<EditorView>();

const build = () => codeState({ text, path, line: untrack(() => line), label: path, onlinepick });

onMount(() => {
  const created = new EditorView({ parent: host, state: untrack(build) });
  view = created;
  revealLine(
    created,
    untrack(() => line),
  );

  return () => created.destroy();
});

// A new file: a new document, coloured for its language.
$effect(() => {
  const next = build();
  const current = untrack(() => view);

  if (!current) return;

  current.setState(next);
  revealLine(
    current,
    untrack(() => line),
  );
});

// A new line in view: light it and bring it to the middle, without rebuilding.
$effect(() => {
  const n = line;
  const current = view;

  if (!current) return;

  untrack(() => {
    current.dispatch({ effects: target.reconfigure(targetLine(current.state.doc, n)) });
    revealLine(current, n);
  });
});
</script>

<div class="code" bind:this={host}></div>

<style>
  .code {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
</style>
