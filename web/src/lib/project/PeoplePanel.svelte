<script lang="ts">
import { setup, workspace } from '../adapters/index.ts';
import AgentHoverCard from '../components/AgentHoverCard.svelte';
import LimitRow from '../components/LimitRow.svelte';
import MachineRow from '../components/MachineRow.svelte';
import MemberRow from '../components/MemberRow.svelte';
import SectionHeader from '../components/SectionHeader.svelte';
import TeamGroup from '../components/TeamGroup.svelte';
import { type IconName, iconPaths } from '../icons/paths.ts';
import type { Agent } from '../proto/Agent.ts';
import { pickerAgents } from '../home/agents.ts';
import { liveWorkspace } from './live.svelte.ts';
import { resetIn } from './reset-in.ts';
import { teamTone } from './team-tone.ts';

let { projectId }: { projectId: string } = $props();

const live = liveWorkspace();

const data = $derived.by(() => {
  void live.revision;
  const agents = workspace.agents(projectId);
  const teams = workspace.teams(projectId).map((team) => ({
    team,
    members: agents
      .filter((a) => a.team_id === team.id)
      .sort((a, b) => Number(b.name === team.lead) - Number(a.name === team.lead)),
  }));

  const names = new Set(agents.map((a) => a.name));
  const machines = workspace.machines();
  const used = machines.filter((m) => m.used_by.some((n) => names.has(n)));
  const idle = machines.filter((m) => !used.includes(m));

  return { agents, teams, used, idle };
});

/** Limits of the installed engines (all of them before any is installed). */
const limits = $derived.by(() => {
  void live.revision;
  const all = workspace.limits();

  return pickerAgents(setup.state().installed).flatMap((agent) => {
    const limit = all.find((l) => l.engine === agent.id);

    return limit ? [{ agent, limit }] : [];
  });
});
const isIcon = (name: string): name is IconName => Object.hasOwn(iconPaths, name);
const teamIcon = (icon: string): IconName => (isIcon(icon) ? icon : 'users');
const usersOf = (usedBy: string[]): Agent[] => data.agents.filter((a) => usedBy.includes(a.name));
</script>

<div class="people">
  <SectionHeader>TEAM</SectionHeader>
  {#each data.teams as { team, members } (team.id)}
    <TeamGroup name={team.name} icon={teamIcon(team.icon)} tone={teamTone(team.icon)} count={members.length}>
      {#each members as agent (agent.name)}
        <MemberRow {agent} tone={teamTone(team.icon)}>
          {#snippet hover(picture)}
            <AgentHoverCard {agent}>{@render picture()}</AgentHoverCard>
          {/snippet}
        </MemberRow>
      {/each}
    </TeamGroup>
  {/each}

  <section aria-label="Limits">
    <SectionHeader>LIMITS</SectionHeader>
    {#each limits as { agent, limit } (agent.id)}
      <LimitRow
        name={agent.name}
        logo={agent.logo}
        session={{ pct: limit.session.pct, resets: resetIn(limit.session.resetsAt, Date.now()) }}
        week={{ pct: limit.week.pct, resets: resetIn(limit.week.resetsAt, Date.now()) }}
      />
    {/each}
  </section>

  <section aria-label="Machines">
    <SectionHeader>MACHINES</SectionHeader>
    {#each data.used as machine (machine.id)}
      <MachineRow {machine} users={usersOf(machine.used_by)} />
    {/each}
    {#if data.idle.length > 0}
      <p class="idle">+ {data.idle.length} idle · {data.idle.map((m) => m.name).join(', ')}</p>
    {/if}
  </section>
</div>

<style>
  .people {
    padding-bottom: var(--space-6);
  }

  .idle {
    padding: var(--space-2) var(--space-6);
    color: var(--grey-dim);
    font-size: var(--text-small);
  }
</style>
