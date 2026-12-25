<script lang="ts">
const sizes = [
  { token: '--text', label: 'default', px: '16.5px' },
  { token: '--text-small', label: 'small', px: '14px' },
  { token: '--text-tiny', label: 'tiny', px: '11px' },
];
const faces = [
  { face: 'regular', weight: 400, style: 'normal' },
  { face: 'bold', weight: 700, style: 'normal' },
  { face: 'italic', weight: 400, style: 'italic' },
];
const sample = 'Pearl: plan v2 ready · WA login flow — 4 devs, ~2 days. 0123456789 ✓ └ › ▾';
const glyphs =
  'ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz {}[]()<>=+-*/&|!?:;.,\'"`~@#$%^_';
</script>

{#each sizes as size (size.token)}
  <div class="size">
    <div class="meta">{size.label} · {size.px} · var({size.token})</div>
    {#each faces as face (face.face)}
      <p
        class="line"
        data-size={size.px}
        data-face={face.face}
        style:font-size="var({size.token})"
        style:font-weight={face.weight}
        style:font-style={face.style}
      >
        <span class="face">{face.face}</span>{sample}
      </p>
    {/each}
    <p class="line glyphs" style:font-size="var({size.token})" style:font-style="italic">
      <span class="face">italic</span>{glyphs}
    </p>
  </div>
{/each}

<div class="size">
  <div class="meta">markdown headings (rendered markdown only)</div>
  <div class="markdown">
    <h1>Plan v2: WA login flow</h1>
    <h2>Risks</h2>
    <h3>Token storage</h3>
    <p>Session tokens move to the <em>Android Keystore</em>. <strong>Cost:</strong> +1 day.</p>
  </div>
</div>

<style>
  .size + .size {
    margin-top: var(--space-6);
    padding-top: var(--space-5);
    border-top: 1px solid var(--bg3);
  }

  .meta {
    margin-bottom: var(--space-2);
    font-size: var(--text-tiny);
    color: var(--grey-dim);
  }

  .line {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .face {
    display: inline-block;
    width: 8ch;
    color: var(--grey);
  }

  .glyphs {
    color: var(--fg-bright);
  }
</style>
