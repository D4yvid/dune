<script lang="ts">
import { setup, workspace } from '../adapters/index.ts';
import AgentPopover from '../components/AgentPopover.svelte';
import LimitRow from '../components/LimitRow.svelte';
import MachineRow from '../components/MachineRow.svelte';
import MemberRow from '../components/MemberRow.svelte';
import PanelSection from '../components/PanelSection.svelte';
import TeamGroup from '../components/TeamGroup.svelte';
import { type IconName, iconPaths } from '../icons/paths.ts';
import type { Agent } from '../proto/Agent.ts';
import type { Machine } from '../proto/Machine.ts';
import { pickerAgents } from '../home/agents.ts';
import { sessionHref, sessionTail } from './sessions.ts';
import { liveWorkspace } from './live.svelte.ts';
import { resetIn } from './reset-in.ts';
import { teamTone } from './team-tone.ts';

let {
  projectId,
  threadId,
}: {
  projectId: string /** The open chat: Team lists only who can post there. */;
  threadId?: string;
} = $props();

const live = liveWorkspace();

const data = $derived.by(() => {
  void live.revision;
  const agents = workspace.agents(projectId);
  const thread = threadId ? workspace.threads(projectId).find((t) => t.id === threadId) : undefined;
  const allowed = (a: Agent) => !thread || thread.participants.includes(a.name);
  const teams = workspace
    .teams(projectId)
    .map((team) => ({
      team,
      members: agents
        .filter((a) => a.team_id === team.id && allowed(a))
        .sort((a, b) => Number(b.name === team.lead) - Number(a.name === team.lead)),
    }))
    .filter(({ members }) => members.length > 0);

  const names = new Set(agents.map((a) => a.name));
  const busy = (m: Machine) => m.used_by.some((n) => names.has(n));
  const machines = [...workspace.machines()].sort((a, b) => Number(busy(b)) - Number(busy(a)));

  return { agents, teams, machines };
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
  <PanelSection title="Team">
  {#each data.teams as { team, members } (team.id)}
    <TeamGroup name={team.name} icon={teamIcon(team.icon)} tone={teamTone(team.icon)} count={members.length}>
      {#each members as agent (agent.name)}
        <MemberRow {agent} tone={teamTone(team.icon)}>
          {#snippet hover(picture)}
            <AgentPopover {agent} sessionHref={sessionHref(projectId, agent.name)} tail={sessionTail(agent)}>{@render picture()}</AgentPopover>
          {/snippet}
        </MemberRow>
      {/each}
    </TeamGroup>
  {/each}
  </PanelSection>

  <PanelSection title="Limits">
    {#each limits as { agent, limit } (agent.id)}
      <LimitRow
        name={agent.name}
        logo={agent.logo}
        session={{ pct: limit.session.pct, resets: resetIn(limit.session.resetsAt, Date.now()) }}
        week={{ pct: limit.week.pct, resets: resetIn(limit.week.resetsAt, Date.now()) }}
      />
    {/each}
  </PanelSection>

  <PanelSection title="Machines">
    {#each data.machines as machine (machine.id)}
      <MachineRow {machine} users={usersOf(machine.used_by)} />
    {/each}
  </PanelSection>
</div>

<style>
  .people {
    padding-bottom: var(--space-6);
  }

</style>
