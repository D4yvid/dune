<script lang="ts">
import { workspace } from '../adapters/index.ts';
import { teamTone } from './team-tone.ts';
import { filterLog, type LogFilter, parseLogbook } from './logbook.ts';

let { projectId, markdown, filter }: { projectId: string; markdown: string; filter: LogFilter } =
  $props();

const events = $derived(parseLogbook(markdown));
const unique = (values: string[]) => [...new Set(values)];
const shown = $derived(filterLog(events, filter));
const days = $derived(
  unique(shown.map((e) => e.day)).map((d) => ({
    day: d,
    events: shown.filter((e) => e.day === d),
  })),
);
const hues = $derived.by(() => {
  const teams = Object.fromEntries(workspace.teams(projectId).map((t) => [t.id, teamTone(t.icon)]));

  return Object.fromEntries(workspace.agents(projectId).map((a) => [a.name, teams[a.team_id]]));
});
const dayLabel = (iso: string) =>
  new Date(`${iso}T12:00:00`).toLocaleDateString([], {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
  });
</script>

<div class="logbook">

  {#each days as group (group.day)}
    <section class="day" aria-label={dayLabel(group.day)}>
      <h2 class="date">{dayLabel(group.day)}</h2>
      <ol class="tl">
        {#each group.events as event, i (`${event.time}-${i}`)}
          <li class="tl-item">
            <span class="tl-node" data-hue={hues[event.agent]} aria-hidden="true"></span>
            <div class="event">
              <p class="line">
                <time class="time">{event.time}</time>
                <span class="who" data-hue={hues[event.agent]}>{event.agent}</span>
                <span class="kind">{event.kind}</span>
              </p>
              <p class="text">{event.text}</p>
            </div>
          </li>
        {/each}
      </ol>
    </section>
  {:else}
    <p class="empty">No events match.</p>
  {/each}
</div>

<style>
  .logbook {
    display: grid;
    gap: var(--space-6);
    max-width: 760px;
  }


  .date {
    margin-bottom: var(--space-4);
    color: var(--fg-bright);
  }

  .tl {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .event {
    display: grid;
    gap: var(--space-1);
    min-width: 0;
  }

  .line {
    display: flex;
    align-items: baseline;
    gap: var(--space-4);
  }

  .time {
    color: var(--grey);
  }

  .who {
    color: var(--hue, var(--fg-bright));
  }

  .kind {
    padding: 0 var(--space-2);
    border: 1px solid var(--bg3);
    color: var(--grey);
  }

  .text {
    color: var(--fg);
  }

  .empty {
    color: var(--grey-dim);
  }
</style>
