<script lang="ts">
import Checkbox from '../../components/Checkbox.svelte';
import DateTimePicker from '../../components/DateTimePicker.svelte';
import PixelClock from '../../components/PixelClock.svelte';
import AttachMenu from '../../components/AttachMenu.svelte';
import EntitySelect from '../../components/EntitySelect.svelte';
import RadioGroup from '../../components/RadioGroup.svelte';
import SearchInput from '../../components/SearchInput.svelte';
import Select from '../../components/Select.svelte';
import KitSection from '../KitSection.svelte';

let touches = $state(true);
let engine = $state('claude-code');
let refresh = $state('live');
let team = $state('devs');
let agent = $state('Tony');
let query = $state('');
let day = $state('2026-12-24');
let moment = $state('2026-12-24T16:30');
</script>

<KitSection title="Checkbox">
  <Checkbox label="Show touches" showLabel bind:checked={touches} />
</KitSection>

<KitSection title="RadioGroup">
  <RadioGroup
    legend="Default agent"
    choices={[
      { value: 'claude-code', label: 'Claude Code', image: '/brands/agents/claude-code.svg' },
      { value: 'codex', label: 'Codex', image: '/brands/agents/codex.svg' },
      { value: 'antigravity', label: 'Antigravity', image: '/brands/agents/antigravity.svg' },
    ]}
    bind:value={engine}
  />
</KitSection>

<KitSection title="Select">
  <Select
    label="Refresh"
    options={[
      { value: 'live', label: 'live' },
      { value: '5s', label: '5s' },
      { value: 'paused', label: 'paused' },
    ]}
    bind:value={refresh}
  />
  <Select
    label="Team"
    borderless
    chevron={false}
    options={[
      { value: 'devs', label: 'Devs', icon: 'code' },
      { value: 'quality', label: 'Quality', icon: 'shield' },
    ]}
    bind:value={team}
  />
  <Select label="Add label" hideLabel borderless chevron={false} placeholder="Add label" icon="plus" options={[{ value: 'android', label: 'android' }]} />
</KitSection>

<KitSection title="AttachMenu">
  <AttachMenu onfiles={() => {}} />
</KitSection>

<KitSection title="EntitySelect">
  <EntitySelect
    label="Agent"
    options={[
      { value: 'Tony', title: 'Tony', subtitle: 'Code · 2 events', picture: null, hue: 'blue' },
      { value: 'Saul', title: 'Saul', subtitle: 'Security · 1 event', picture: null, hue: 'green' },
      { value: 'plan', title: 'plan', subtitle: 'kind · 2 events', icon: 'label' },
    ]}
    bind:value={agent}
  />
</KitSection>

<KitSection title="SearchInput">
  <SearchInput label="Search events" bind:value={query} />
</KitSection>

<KitSection title="DateTimePicker">
  <DateTimePicker label="Day" marked={['2026-12-20', '2026-12-23', '2026-12-24']} bind:value={day} />
  <DateTimePicker label="Run at" withTime bind:value={moment} />
</KitSection>

<KitSection title="PixelClock">
  <PixelClock time={{ hours: 1, minutes: 43, seconds: 31 }} />
</KitSection>
