<script lang="ts">
import { workspace } from '../adapters/index.ts';
import PaneHeader from '../components/PaneHeader.svelte';
import NotFound from '../shell/NotFound.svelte';
import CodegraphTool from './CodegraphTool.svelte';
import ProjectGate from './ProjectGate.svelte';
import MachinesTool from './MachinesTool.svelte';
import SkillsTool from './SkillsTool.svelte';

let { projectId, toolId }: { projectId: string; toolId: string } = $props();

const skills = $derived(workspace.skills(projectId));
</script>

<ProjectGate {projectId}>
{#if toolId === 'codegraph'}
  <PaneHeader icon="circuit-board" title="codegraph" meta="symbols in this project" />
  <div class="body"><CodegraphTool symbols={workspace.symbols(projectId)} /></div>
{:else if toolId === 'skills'}
  <PaneHeader icon="wand" title="skills · {skills.length}" meta="global and project skills" />
  <div class="body"><SkillsTool {skills} /></div>
{:else if toolId === 'machines'}
  <PaneHeader icon="server" title="machines" meta="every machine dune can use" />
  <div class="body"><MachinesTool machines={workspace.machines()} agents={workspace.agents(projectId)} /></div>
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
