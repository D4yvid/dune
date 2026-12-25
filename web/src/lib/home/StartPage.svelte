<script lang="ts">
import { goto } from '$app/navigation';
import { conversations, setup } from '../adapters/index.ts';
import { pickerAgents } from './agents.ts';
import StartScreen from './StartScreen.svelte';
import { starter } from './start.ts';

/** `replace`: the conversation replaces this page in history (New chat), so back skips it. */
let { replace = false }: { replace?: boolean } = $props();

const agents = pickerAgents(setup.state().installed);
let busy = $state(false);
const start = starter(
  conversations,
  (path) => (replace ? goto(path, { replaceState: true }) : goto(path)),
  (value) => (busy = value),
);
</script>

<StartScreen {agents} {busy} onstart={start} />
