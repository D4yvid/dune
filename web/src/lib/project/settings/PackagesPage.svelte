<script lang="ts">
import { nixPackages } from '../../adapters/index.ts';
import type { PackageKind } from '../../adapters/nix-packages.ts';
import type { ProjectSettings } from '../../adapters/project-settings.ts';
import OptionRow from '../../components/OptionRow.svelte';
import SearchInput from '../../components/SearchInput.svelte';
import Select from '../../components/Select.svelte';

/**
 * Tools & languages: a search over nixpkgs with filters beside it, and the onboarding's list to
 * install from. Languages and tools come as bundles; Libraries filter by package set; Packages
 * is every attribute, for whoever wants exactly one.
 */
let {
  kind,
  s,
  put,
}: {
  kind: PackageKind;
  s: ProjectSettings;
  put: <K extends keyof ProjectSettings>(key: K, value: ProjectSettings[K]) => void;
} = $props();

const NOUN: Record<PackageKind, string> = {
  language: 'languages',
  tool: 'tools',
  library: 'libraries',
  package: 'packages',
};
const SHOWN = 100;

let query = $state('');
let show = $state('all');
let set = $state('');

const installed = (attrs: string[]) => attrs.every((a) => s.packages.includes(a));
const found = $derived(
  nixPackages
    .search({ text: query, kind, set: set || undefined })
    .filter((p) => show === 'all' || installed(p.attrs) === (show === 'installed')),
);
const toggle = (attrs: string[], on: boolean) =>
  put(
    'packages',
    on ? [...new Set([...s.packages, ...attrs])] : s.packages.filter((a) => !attrs.includes(a)),
  );
</script>

<div class="bar">
  <div class="search"><SearchInput label="Search {NOUN[kind]}" bind:value={query} /></div>
  <div class="filter">
    <Select
      label="Show"
      hideLabel
      icon="filter"
      options={[
        { value: 'all', label: 'All' },
        { value: 'installed', label: 'Installed' },
        { value: 'missing', label: 'Not installed' },
      ]}
      bind:value={show}
    />
  </div>
  {#if kind === 'library'}
    <div class="filter">
      <Select label="Package set" hideLabel options={[{ value: '', label: 'Every set' }, ...nixPackages.sets().map((x) => ({ value: x.id, label: x.label }))]} bind:value={set} />
    </div>
  {/if}
</div>

<div class="list">
  {#each found.slice(0, SHOWN) as p (p.id)}
    <OptionRow
      name={p.name}
      description={[p.description, p.version, p.attrs.length > 1 ? p.attrs.join(' ') : p.set ? p.id : ''].filter(Boolean).join(' · ')}
      logo={p.logo}
      checked={installed(p.attrs)}
      onchange={(on) => toggle(p.attrs, on)}
    />
  {:else}
    <p class="empty">No {NOUN[kind]} match{query.trim() ? ` "${query.trim()}"` : ''}.</p>
  {/each}
  {#if found.length > SHOWN}<p class="empty">{found.length - SHOWN} more: narrow the search.</p>{/if}
</div>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin-bottom: var(--space-4);
  }

  .search {
    flex: 1;
    min-width: 220px;
  }

  .filter {
    flex: none;
    min-width: 160px;
  }

  .list {
    display: grid;
    gap: var(--space-2);
  }

  .empty {
    padding: var(--space-5);
    color: var(--grey-dim);
  }
</style>
