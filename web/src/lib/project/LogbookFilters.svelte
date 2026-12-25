<script lang="ts">
import { workspace } from '../adapters/index.ts';
import DateTimePicker from '../components/DateTimePicker.svelte';
import EntitySelect, { type EntityOption } from '../components/EntitySelect.svelte';
import SearchInput from '../components/SearchInput.svelte';
import { type LogEvent, type LogFilter, parseLogbook } from './logbook.ts';
import { teamTone } from './team-tone.ts';

/** The log book's search and filters, for the pane's top bar. */
let {
  projectId,
  markdown,
  filter = $bindable(),
}: { projectId: string; markdown: string; filter: LogFilter } = $props();

const events = $derived(parseLogbook(markdown));
const count = (pick: (e: LogEvent) => boolean) => {
  const n = events.filter(pick).length;

  return `${n} ${n === 1 ? 'event' : 'events'}`;
};
const unique = (values: string[]) => [...new Set(values)];
const anyOf = (title: string): EntityOption => ({ value: '', title, subtitle: count(() => true) });

const agents = $derived.by<EntityOption[]>(() => {
  const teams = workspace.teams(projectId);
  const people = workspace.agents(projectId);

  return [
    { ...anyOf('Any agent'), icon: 'users' },
    ...unique(events.map((e) => e.agent)).map((name) => {
      const agent = people.find((a) => a.name === name);
      const team = teams.find((t) => t.id === agent?.team_id);

      return {
        value: name,
        title: name,
        subtitle: team
          ? `${team.name} · ${count((e) => e.agent === name)}`
          : count((e) => e.agent === name),
        picture: agent?.picture ?? null,
        hue: team ? teamTone(team.icon) : undefined,
      };
    }),
  ];
});

const kinds = $derived<EntityOption[]>([
  { ...anyOf('Any kind'), icon: 'label' },
  ...unique(events.map((e) => e.kind)).map((kind) => ({
    value: kind,
    title: kind,
    subtitle: count((e) => e.kind === kind),
    icon: 'label' as const,
  })),
]);
</script>

<div class="filters">
  <span class="search">
    <SearchInput label="Search the log book" placeholder="Search events…" bind:value={filter.query} />
  </span>
  <DateTimePicker label="Day" hideLabel placeholder="Any day" marked={unique(events.map((e) => e.day))} bind:value={filter.day} />
  <EntitySelect label="Agent" hideLabel options={agents} bind:value={filter.agent} />
  <EntitySelect label="Kind" hideLabel options={kinds} bind:value={filter.kind} />
</div>

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-3);
  }

  .search {
    width: 220px;
  }
</style>
