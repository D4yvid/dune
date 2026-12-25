<script lang="ts">
import { workspace } from '../adapters/index.ts';
import PaneHeader from '../components/PaneHeader.svelte';
import ComingSoon from '../shell/ComingSoon.svelte';
import NotFound from '../shell/NotFound.svelte';
import CodegraphTool from './CodegraphTool.svelte';
import ProjectGate from './ProjectGate.svelte';
import MachinesTool from './MachinesTool.svelte';
import SkillsTool from './SkillsTool.svelte';
import StateMachinesTool from './StateMachinesTool.svelte';
import TerminalTool from './TerminalTool.svelte';
import { toolById } from './tools.ts';

let { projectId, toolId }: { projectId: string; toolId: string } = $props();

const skills = $derived(workspace.skills(projectId));
const tool = $derived(toolById(toolId));
</script>

<ProjectGate {projectId}>
{#if toolId === 'symbols'}
  <PaneHeader icon="circuit-board" title="Symbols" meta="code symbols in this project" />
  <div class="body"><CodegraphTool symbols={workspace.symbols(projectId)} /></div>
{:else if toolId === 'skills'}
  <PaneHeader icon="wand" title="Skills · {skills.length}" meta="global and project skills" />
  <div class="body"><SkillsTool {skills} /></div>
{:else if toolId === 'machines'}
  <PaneHeader icon="server" title="Machines" meta="every machine dune can use" />
  <div class="body"><MachinesTool machines={workspace.machines()} agents={workspace.agents(projectId)} /></div>
{:else if toolId === 'state-machines'}
  <PaneHeader icon="algorithm" title="State machines" meta="found in the code" />
  <div class="body pad"><StateMachinesTool machines={workspace.stateMachines(projectId)} /></div>
{:else if toolId === 'terminal'}
  <PaneHeader icon="terminal" title="Terminal" meta="/work/{projectId}" />
  <div class="body"><TerminalTool {projectId} /></div>
{:else if tool}
  <PaneHeader icon={tool.icon} title={tool.label} />
  <ComingSoon title={tool.label} />
{:else}
  <NotFound
    title="Tool not found"
    href="/p/{projectId}"
    label="Back to {workspace.project(projectId)?.name ?? 'the project'}"
  />
{/if}
</ProjectGate>

<style>
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .pad {
    padding: 0 var(--space-6);
  }
</style>
