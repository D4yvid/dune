<script lang="ts">
import { workspace } from '../adapters/index.ts';
import PaneHeader from '../components/PaneHeader.svelte';
import ComingSoon from '../shell/ComingSoon.svelte';
import NotFound from '../shell/NotFound.svelte';
import ProjectGate from './ProjectGate.svelte';
import MachinesTool from './MachinesTool.svelte';
import SkillsTool from './SkillsTool.svelte';
import SourceTool from './source/SourceTool.svelte';
import WorkItemsTool from './work/WorkItemsTool.svelte';
import SymbolsTool from './SymbolsTool.svelte';
import StateMachinesTool from './StateMachinesTool.svelte';
import TerminalTabs from './TerminalTabs.svelte';
import { toolById } from './tools.ts';

let { projectId, toolId }: { projectId: string; toolId: string } = $props();

const skills = $derived(workspace.skills(projectId));
const tool = $derived(toolById(toolId));
</script>

<ProjectGate {projectId}>
{#if toolId === 'work-items'}
  <WorkItemsTool {projectId} />
{:else if toolId === 'source'}
  <SourceTool {projectId} />
{:else if toolId === 'symbols'}
  <SymbolsTool {projectId} symbols={workspace.symbols(projectId)} />
{:else if toolId === 'skills'}
  <PaneHeader icon="wand" title="Skills · {skills.length}" meta="global and project skills" />
  <div class="body"><SkillsTool {skills} /></div>
{:else if toolId === 'machines'}
  <PaneHeader icon="server" title="Machines" meta="every machine dune can use" />
  <div class="body"><MachinesTool machines={workspace.machines()} agents={workspace.agents(projectId)} /></div>
{:else if toolId === 'state-machines'}
  <StateMachinesTool machines={workspace.stateMachines(projectId)} />
{:else if toolId === 'terminal'}
  <h1 class="visually-hidden">Terminal</h1>
  <TerminalTabs {projectId} />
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

</style>
