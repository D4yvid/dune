<script lang="ts">
import type { ProjectSettings } from '../../adapters/project-settings.ts';
import ApprovalsPage from './ApprovalsPage.svelte';
import GeneralPage from './GeneralPage.svelte';
import PackagesPage from './PackagesPage.svelte';
import type { PackageKind } from '../../adapters/nix-packages.ts';
import Select from '../../components/Select.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import TextInput from '../../components/TextInput.svelte';
import Toggle from '../../components/Toggle.svelte';

/** The project's own pages: General, Git, what needs the owner, and notifications. */
let {
  projectId,
  page,
  s,
  put,
}: {
  projectId: string;
  page: string;
  s: ProjectSettings;
  put: <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) => void;
} = $props();

const KINDS: Record<string, PackageKind> = {
  languages: 'language',
  tools: 'tool',
  libraries: 'library',
  packages: 'package',
};
</script>

{#if page === 'general'}
  <GeneralPage {projectId} {s} {put} />
{:else if page === 'git'}
  <SettingRow label="Branch prefix" description="Agents open their branches under it.">
    <div class="field"><TextInput label="Branch prefix" hideLabel value={s.branchPrefix} onchange={(e) => put('branchPrefix', e.currentTarget.value)} /></div>
  </SettingRow>
  <SettingRow label="Isolated worktrees" description="Each agent works in a git worktree of its own." compact>
    <Toggle label="Isolated worktrees" checked={s.isolatedWorktrees} onchange={(v) => put('isolatedWorktrees', v)} />
  </SettingRow>
{:else if page.startsWith('tools/') && KINDS[page.slice(6)]}
  <PackagesPage kind={KINDS[page.slice(6)] ?? 'package'} {s} {put} />
{:else if page === 'approvals/rules'}
  <ApprovalsPage {projectId} {s} {put} />
{:else if page === 'notifications'}
  <SettingRow label="Notify me about" description="What reaches your phone and this browser.">
    <Select
      label="Notify me about"
      hideLabel
      options={[
        { value: 'everything', label: 'Everything' },
        { value: 'approvals', label: 'Approvals only' },
        { value: 'nothing', label: 'Nothing' },
      ]}
      value={s.notify}
      onchange={(v) => put('notify', v as ProjectSettings['notify'])}
    />
  </SettingRow>
{/if}

<style>
  .field {
    width: 260px;
  }

</style>
