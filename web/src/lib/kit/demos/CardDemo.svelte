<script lang="ts">
import Card from '../../components/Card.svelte';
import Icon from '../../components/Icon.svelte';
import type { IconName } from '../../icons/paths.ts';
import KitSection from '../KitSection.svelte';

type Item = {
  accent: 'warn' | 'red' | 'blue';
  icon: IconName;
  title: string;
  summary: string;
  where: string;
};

const inbox: Item[] = [
  {
    accent: 'warn',
    icon: 'file-text',
    title: 'Plan v2 ready',
    summary: 'Pearl wants to start the WA login flow: 4 devs, Keystore for tokens, ~2 days.',
    where: '#agents › WA login flow',
  },
  {
    accent: 'red',
    icon: 'upload',
    title: 'Deploy to prod',
    summary: 'Pearl wants to reload nginx on prod with the new rate-limit config.',
    where: '#agents › nginx rate limit · infra',
  },
  {
    accent: 'blue',
    icon: 'git-merge',
    title: 'Merge ready',
    summary: 'fuzz adb bridge: tests green, pentest 0 findings, improver 1 note.',
    where: '#agents › fuzz adb bridge · dune',
  },
];

let opened = $state('');
</script>

<KitSection title="Card">
  <div class="stack">
    <Card>
      <div class="ttl">Static card</div>
      <div class="sub">No accent, not clickable.</div>
    </Card>
    {#each inbox as item (item.title)}
      <Card accent={item.accent} onclick={() => (opened = item.title)}>
        <div class="ttl" data-accent={item.accent}><Icon name={item.icon} /> {item.title}</div>
        <div class="sum">{item.summary}</div>
        <div class="go"><Icon name="corner-down-right" /> {item.where}</div>
      </Card>
    {/each}
    <span class="note">last opened: {opened || '—'}</span>
  </div>
</KitSection>

<style>
  .stack {
    display: grid;
    gap: var(--space-3);
    max-width: 420px;
  }

  .ttl {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    color: var(--fg-bright);
  }

  .ttl[data-accent='warn'] :global(.icon) {
    color: var(--yellow);
  }

  .ttl[data-accent='red'] :global(.icon) {
    color: var(--red);
  }

  .ttl[data-accent='blue'] :global(.icon) {
    color: var(--blue);
  }

  .sub,
  .note {
    font-size: var(--text-tiny);
    color: var(--grey);
  }

  .sum {
    margin-top: 3px;
    font-size: var(--text-small);
  }

  .go {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-top: 5px;
    font-size: var(--text-tiny);
    color: var(--grey);
  }
</style>
