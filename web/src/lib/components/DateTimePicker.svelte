<script lang="ts">
import { Popover } from 'bits-ui';
import Calendar from './Calendar.svelte';
import { longDate, pad, readMoment, shortMoment, wrap, writeMoment } from './date-time.ts';
import Icon from './Icon.svelte';
import PixelClock from './PixelClock.svelte';

/**
 * A field that opens a calendar, under a pixel clock. With `withTime` the
 * clock shows the chosen time and steppers set it; without, the clock shows
 * now. `value` is '2026-12-25', '2026-12-25T14:30', or '' for none.
 */
let {
  label,
  value = $bindable(''),
  withTime = false,
  hideLabel = false,
  placeholder = 'Any date',
  marked = [],
  onchange,
}: {
  label: string;
  value?: string;
  withTime?: boolean;
  hideLabel?: boolean;
  placeholder?: string;
  /** ISO dates that carry something: dotted in the calendar. */
  marked?: string[];
  onchange?: (value: string) => void;
} = $props();

const id = $props.id();
let open = $state(false);
const moment = $derived(readMoment(value));
const todayIso = () => {
  const d = new Date();

  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
};

function set(next: string) {
  value = next;
  onchange?.(next);
}

function pickDate(date: string) {
  if (!date) return;

  set(writeMoment({ date, hours: moment?.hours ?? 12, minutes: moment?.minutes ?? 0 }, withTime));

  if (!withTime) open = false;
}

function step(unit: 'hours' | 'minutes', by: number) {
  const m = moment ?? { date: todayIso(), hours: 12, minutes: 0 };
  const next = { ...m, [unit]: wrap(m[unit] + by, unit === 'hours' ? 24 : 60) };

  set(writeMoment(next, true));
}
</script>

<div class="picker">
  <span class={['label', { 'visually-hidden': hideLabel }]} id="{id}-label">{label}</span>
  <Popover.Root bind:open>
    <Popover.Trigger class="dune-select-trigger date-trigger" aria-labelledby="{id}-label {id}-value">
      <Icon name={withTime ? 'clock' : 'calendar'} />
      <span class="value" id="{id}-value">{moment ? shortMoment(moment, withTime) : placeholder}</span>
      <Icon name="chevron-down" />
    </Popover.Trigger>
    <Popover.Portal>
      <Popover.Content class="date-popover" sideOffset={4} align="end">
        <div class="time">
          <PixelClock time={withTime && moment ? { hours: moment.hours, minutes: moment.minutes } : undefined} />
          {#if withTime}
            <div class="steppers">
              {#each [['hours', 'Hour'], ['minutes', 'Minute']] as const as [unit, name], i (unit)}
                {#if i === 1}<span class="colon">:</span>{/if}
                <span class="stepper">
                  <button type="button" aria-label="{name} up" onclick={() => step(unit, 1)}><Icon name="chevron-up" /></button>
                  <span class="digits">{pad(moment?.[unit] ?? (unit === 'hours' ? 12 : 0))}</span>
                  <button type="button" aria-label="{name} down" onclick={() => step(unit, -1)}><Icon name="chevron-down" /></button>
                </span>
              {/each}
            </div>
          {/if}
          <p class="long">{moment ? longDate(moment.date) : longDate(todayIso())}</p>
        </div>
        <Calendar value={moment?.date ?? ''} {marked} label={label} onchange={pickDate} />
        {#if value}
          <button type="button" class="clear" onclick={() => { set(''); open = false; }}>Clear</button>
        {/if}
      </Popover.Content>
    </Popover.Portal>
  </Popover.Root>
</div>

<style>
  .picker {
    display: inline-grid;
    gap: var(--space-2);
  }

  .label {
    color: var(--grey);
  }

  .value {
    flex: 1;
    text-align: left;
    white-space: nowrap;
  }

  :global(.date-popover) {
    z-index: 50;
    display: grid;
    gap: var(--space-5);
    width: 320px;
    padding: var(--space-5);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  .time {
    display: grid;
    justify-items: center;
    gap: var(--space-3);
    padding-bottom: var(--space-5);
    border-bottom: 1px solid var(--bg3);
  }

  .long {
    color: var(--grey);
  }

  .steppers {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .stepper {
    display: grid;
    justify-items: center;
  }

  .stepper button {
    display: grid;
    place-items: center;
    width: 32px;
    height: 24px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--grey);
    cursor: pointer;
  }

  .stepper button:hover {
    color: var(--fg-bright);
  }

  .digits,
  .colon {
    color: var(--fg-bright);
    line-height: 1;
  }

  .clear {
    height: var(--field-height);
    border: 1px solid var(--bg3);
    background: var(--bg0);
    color: var(--fg);
    font: inherit;
    cursor: pointer;
  }

  .clear:hover {
    border-color: var(--purple);
    color: var(--fg-bright);
  }
</style>
