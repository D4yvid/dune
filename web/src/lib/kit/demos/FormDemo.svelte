<script lang="ts">
import Checkbox from '../../components/Checkbox.svelte';
import RadioGroup from '../../components/RadioGroup.svelte';
import Select from '../../components/Select.svelte';
import KitSection from '../KitSection.svelte';

let touches = $state(true);
let engine = $state('claude-code');
let refresh = $state('live');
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
</KitSection>
