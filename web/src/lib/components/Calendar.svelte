<script lang="ts">
import { type DateValue, getLocalTimeZone, parseDate, today } from '@internationalized/date';
import { Calendar } from 'bits-ui';
import Icon from './Icon.svelte';

/**
 * A month grid (bits-ui handles keys and focus): month and year steppers on
 * top, days outside the month dimmed, today underlined, the choice filled.
 * `value` is an ISO date ('2026-12-25') or '' for none.
 */
let {
  value = $bindable(''),
  marked = [],
  label = 'Date',
  onchange,
}: {
  value?: string;
  /** ISO dates that carry something (events): drawn with a dot. */
  marked?: string[];
  label?: string;
  onchange?: (value: string) => void;
} = $props();

const parse = (iso: string): DateValue | undefined => {
  try {
    return iso ? parseDate(iso) : undefined;
  } catch {
    return undefined;
  }
};

let placeholder = $state<DateValue>(parse(value) ?? today(getLocalTimeZone()));
const selected = $derived(parse(value));
const marks = $derived(new Set(marked));
const monthName = $derived(
  placeholder.toDate(getLocalTimeZone()).toLocaleDateString([], { month: 'long' }),
);

function choose(next: DateValue | undefined) {
  value = next ? next.toString() : '';
  onchange?.(value);
}
</script>

<Calendar.Root
  type="single"
  class="calendar"
  value={selected}
  onValueChange={choose}
  bind:placeholder
  weekdayFormat="short"
  fixedWeeks
  aria-label={label}
>
  {#snippet children({ months, weekdays })}
    <div class="header">
      <span class="step">
        <button type="button" aria-label="Previous month" onclick={() => (placeholder = placeholder.subtract({ months: 1 }))}
          ><Icon name="chevron-left" /></button
        >
        <span class="name">{monthName}</span>
        <button type="button" aria-label="Next month" onclick={() => (placeholder = placeholder.add({ months: 1 }))}
          ><Icon name="chevron-right" /></button
        >
      </span>
      <span class="step">
        <button type="button" aria-label="Previous year" onclick={() => (placeholder = placeholder.subtract({ years: 1 }))}
          ><Icon name="chevron-left" /></button
        >
        <span class="name">{placeholder.year}</span>
        <button type="button" aria-label="Next year" onclick={() => (placeholder = placeholder.add({ years: 1 }))}
          ><Icon name="chevron-right" /></button
        >
      </span>
    </div>
    {#each months as month (month.value.toString())}
      <Calendar.Grid class="grid">
        <Calendar.GridHead>
          <Calendar.GridRow class="row">
            {#each weekdays as day (day)}<Calendar.HeadCell class="weekday">{day}</Calendar.HeadCell>{/each}
          </Calendar.GridRow>
        </Calendar.GridHead>
        <Calendar.GridBody>
          {#each month.weeks as week (week[0]?.toString())}
            <Calendar.GridRow class="row">
              {#each week as date (date.toString())}
                <Calendar.Cell {date} month={month.value} class="cell">
                  <Calendar.Day class="day" data-marked={marks.has(date.toString()) || undefined} />
                </Calendar.Cell>
              {/each}
            </Calendar.GridRow>
          {/each}
        </Calendar.GridBody>
      </Calendar.Grid>
    {/each}
  {/snippet}
</Calendar.Root>

<style>
  :global(.calendar) {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--bg3);
    background: var(--bg0);
  }

  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: var(--space-3);
    border-bottom: 1px solid var(--bg3);
  }

  .step {
    display: flex;
    align-items: center;
  }

  .step button {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--grey);
    cursor: pointer;
  }

  .step button:hover {
    color: var(--fg-bright);
  }

  .name {
    color: var(--purple);
  }

  :global(.calendar .grid) {
    width: 100%;
    border-collapse: collapse;
  }

  :global(.calendar .weekday) {
    padding-bottom: var(--space-2);
    color: var(--grey);
    font-weight: normal;
  }

  :global(.calendar .cell) {
    padding: 1px;
    text-align: center;
  }

  :global(.calendar .day) {
    position: relative;
    display: grid;
    place-items: center;
    height: 32px;
    min-width: 32px;
    color: var(--fg);
    cursor: pointer;
  }

  :global(.calendar .day:hover) {
    background: var(--bg1);
  }

  :global(.calendar .day[data-outside-month]) {
    color: var(--grey-dim);
  }

  :global(.calendar .day[data-today]) {
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  :global(.calendar .day[data-selected]) {
    background: var(--bg-purple);
    color: var(--fg-bright);
  }

  /* A 2px square under the number: this day has events. */
  :global(.calendar .day[data-marked]::after) {
    content: '';
    position: absolute;
    bottom: 3px;
    left: calc(50% - 1px);
    width: 2px;
    height: 2px;
    background: var(--aqua);
  }
</style>
