<script lang="ts">
import type { CodeWindow } from './preview-data.ts';

/** A few numbered lines of code, the cited one marked. */
let { code }: { code: CodeWindow } = $props();
</script>

<pre class="code" aria-label="Code from {code.path}">{#each code.lines as text, i (i)}<span
      class={['row', { mark: code.first + i === code.mark }]}><span class="n">{code.first + i}</span>{text || ' '}</span
    >{/each}</pre>

<style>
  .code {
    margin: 0;
    padding: var(--space-3) 0;
    overflow: hidden;
    background: var(--bg0);
  }

  .row {
    display: block;
    overflow: hidden;
    padding-right: var(--space-4);
    text-overflow: ellipsis;
    white-space: pre;
  }

  .mark {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  .n {
    display: inline-block;
    width: 4ch;
    margin-right: var(--space-4);
    color: var(--grey);
    text-align: right;
  }
</style>
