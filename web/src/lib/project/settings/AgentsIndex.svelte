<script lang="ts">
import { onMount } from 'svelte';
import { workspace } from '../../adapters/index.ts';
import Avatar from '../../components/Avatar.svelte';
import SettingsEntityList, {
  type SettingsEntity,
} from '../../components/SettingsEntityList.svelte';

/** Settings › Agents: every agent in the project, searchable, each opening its own page. */
let { projectId, orchestrator }: { projectId: string; orchestrator: string } = $props();

let revision = $state(0);

onMount(() => workspace.subscribe(() => revision++));

const agents = $derived.by(() => {
  void revision;

  return workspace
    .agents(projectId)
    .toSorted((a, b) => Number(b.name === orchestrator) - Number(a.name === orchestrator));
});
const teams = $derived(workspace.teams(projectId));
const items = $derived<SettingsEntity[]>(
  agents.map((a) => {
    const team = teams.find((t) => t.id === a.team_id);

    return {
      id: a.name,
      title: a.name,
      subtitle: [team?.name, a.role, `${a.engine} · ${a.model}`].filter(Boolean).join(' · '),
      href: `/p/${projectId}/settings/agents/${encodeURIComponent(a.name)}`,
      keywords: `${a.engine} ${a.model}`,
      badge: a.name === orchestrator ? 'orchestrator' : undefined,
    };
  }),
);
const agentOf = (id: string) => agents.find((a) => a.name === id);
</script>

<SettingsEntityList noun="agents" {items}>
  {#snippet picture(item)}
    <Avatar name={item.title} src={agentOf(item.id)?.picture ?? null} size={36} status={agentOf(item.id)?.status} />
  {/snippet}
</SettingsEntityList>
