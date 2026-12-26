<script lang="ts">
import FilePicker, { type PickerEntry } from '../../components/FilePicker.svelte';
import SettingsEntityList from '../../components/SettingsEntityList.svelte';
import SettingsHeader from '../../components/SettingsHeader.svelte';
import SettingsSection from '../../components/SettingsSection.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import SettingsBody from '../../components/SettingsBody.svelte';
import SettingsIndex from '../../components/SettingsIndex.svelte';
import SettingsTree from '../../components/SettingsTree.svelte';
import Slider from '../../components/Slider.svelte';
import Toggle from '../../components/Toggle.svelte';
import KitSection from '../KitSection.svelte';

let on = $state(true);
let count = $state(6);
let picked = $state('');
let agentName = $state('Tony');
const FILES: Record<string, string[]> = {
  '/home/owner': ['projs/', '.ssh/'],
  '/home/owner/.ssh': ['id_ed25519', 'id_ed25519.pub'],
};
const list = (path: string): PickerEntry[] =>
  (FILES[path] ?? []).map((n) => ({
    name: n.replace('/', ''),
    path: `${path}/${n.replace('/', '')}`,
    dir: n.endsWith('/'),
  }));
</script>

<KitSection title="Toggle">
  <Toggle label="Merges need me" bind:checked={on} />
</KitSection>

<KitSection title="Slider">
  <Slider label="Agents working at once" bind:value={count} min={1} max={16} format={(v) => `up to ${v}`} />
</KitSection>

<KitSection title="SettingRow">
  <div style:max-width="560px">
    <SettingRow label="Merges need me" description="A merge waits in your inbox." compact><Toggle label="Merges need me" bind:checked={on} /></SettingRow>
    <SettingRow label="Agents working at once" description="The rest wait their turn.">
      <Slider label="Agents working at once" bind:value={count} min={1} max={16} />
    </SettingRow>
  </div>
</KitSection>

<KitSection title="SettingsTree">
  <div style:width="280px">
    <SettingsTree
      title="club-device settings"
      backHref="#"
      activePath="#general"
      categories={[
        { title: 'Project', icon: 'box', href: '#project', pages: [{ href: '#general', title: 'General' }, { href: '#git', title: 'Git' }] },
        { title: 'Machines', icon: 'server', href: '#machines', pages: [{ href: '#devbox', title: 'devbox' }], add: { href: '#new', title: 'Add machine' } },
      ]}
    />
  </div>
</KitSection>

<KitSection title="SettingsIndex">
  <div style:max-width="560px">
    <SettingsIndex
      category={{
        title: 'Project',
        icon: 'box',
        href: '#project',
        pages: [
          { href: '#general', title: 'General', icon: 'box', description: 'Name, description and repository.' },
          { href: '#git', title: 'Git', icon: 'git-branch', description: 'Branches and commit trailers.' },
        ],
      }}
    />
  </div>
</KitSection>

<KitSection title="SettingsBody">
  <div style:display="flex" style:height="160px">
    <SettingsBody>
      <SettingRow label="Merges need me" description="A merge waits in your inbox." compact><Toggle label="Merges need me" bind:checked={on} /></SettingRow>
    </SettingsBody>
  </div>
</KitSection>

<KitSection title="FilePicker">
  <FilePicker label="Private key" {list} start="/home/owner" pick="file" onpick={(p) => (picked = p)} />
  <p>{picked}</p>
</KitSection>

<KitSection title="SettingsSection">
  <SettingsSection title="Deploys need me" />
</KitSection>

<KitSection title="SettingsHeader">
  <SettingsHeader
    name={agentName}
    subtitle="reverse engineer"
    onrename={(next) => {
      agentName = next;

      return null;
    }}
  />
</KitSection>

<KitSection title="SettingsEntityList">
  <SettingsEntityList
    noun="agents"
    items={[
      { id: 'pearl', title: 'Pearl', subtitle: 'orchestrator · claude · opus', href: '#pearl', badge: 'orchestrator' },
      { id: 'tony', title: 'Tony', subtitle: 'reverse engineer · claude · opus', href: '#tony' },
    ]}
  />
</KitSection>
