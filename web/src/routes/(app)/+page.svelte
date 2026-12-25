<script lang="ts">
import { goto } from '$app/navigation';
import { conversations, setup } from '#lib/adapters/index.ts';
import { pickerAgents } from '#lib/home/agents.ts';
import StartScreen from '#lib/home/StartScreen.svelte';
import { starter } from '#lib/home/start.ts';

const agents = pickerAgents(setup.state().installed);
const start = starter(conversations, (path) => goto(path));
</script>

<StartScreen {agents} onstart={start} />
