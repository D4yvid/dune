<script lang="ts">
import { goto } from '$app/navigation';
import { conversations, setup } from '#lib/adapters/index.ts';
import { pickerAgents } from '#lib/home/agents.ts';
import StartScreen from '#lib/home/StartScreen.svelte';
import { starter } from '#lib/home/start.ts';

const agents = pickerAgents(setup.state().installed);
let busy = $state(false);
const start = starter(
  conversations,
  (path) => goto(path),
  (value) => (busy = value),
);
</script>

<StartScreen {agents} {busy} onstart={start} />
