<script lang="ts">
import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import '#lib/styles/pwa-base.css';
import '#lib/styles/touch-targets.css';
import type { Snippet } from 'svelte';
import { PwaRoot } from '#lib/pwa/index.ts';

let { children }: { children: Snippet } = $props();
</script>

<PwaRoot>
  {@render children()}
</PwaRoot>
