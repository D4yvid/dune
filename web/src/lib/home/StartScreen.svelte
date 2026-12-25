<script lang="ts">
import Composer from '../components/Composer.svelte';
import Logo from '../components/Logo.svelte';
import QuickTile from '../components/QuickTile.svelte';

let {
  busy = false,
  onstart,
}: {
  busy?: boolean;
  /** The first prompt, for the orchestrator. */
  onstart: (body: string) => void;
} = $props();
</script>

<section class="start">
  <div class="brand">
    <Logo size={48} />
    <h1 class="name">What are we building?</h1>
  </div>
  <div class="tiles">
    <QuickTile icon="folder-plus" title="New project" description="Start from an empty folder" href="/new" />
    <QuickTile icon="folder" title="Open existing" description="A folder already in /work" href="/open" />
    <QuickTile
      icon="git-pull-request"
      title="Clone repository"
      description="From GitHub, GitLab or any git URL"
      href="/clone"
    />
  </div>
  <div class="ask">
    <Composer chat placeholder="Ask anything…" {busy} onsend={(body) => onstart(body)} />
  </div>
</section>

<style>
  .start {
    min-height: 0;
    display: grid;
    flex: 1;
    align-content: center;
    justify-items: center;
    gap: var(--space-7);
    width: min(100%, 760px);
    margin: 0 auto;
    padding: var(--space-7);
    overflow-y: auto;
  }

  .brand {
    display: grid;
    justify-items: center;
    gap: var(--space-5);
  }

  .name {
    color: var(--fg-bright);
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-5);
    width: 100%;
  }

  @media (max-width: 720px) {
    .tiles {
      grid-template-columns: 1fr;
    }
  }

  .ask {
    width: 100%;
  }
</style>
