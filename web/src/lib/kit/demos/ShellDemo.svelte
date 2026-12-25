<script lang="ts">
import Composer from '../../components/Composer.svelte';
import RichText from '../../components/RichText.svelte';
import ChatMessage from '../../components/ChatMessage.svelte';
import QuickTile from '../../components/QuickTile.svelte';
import ServerIcon from '../../components/ServerIcon.svelte';
import KitSection from '../KitSection.svelte';

let sent = $state<string[]>([]);
</script>

<KitSection title="Rail settings">
  <div class="row">
    <ServerIcon label="Home" variant="home" href="#home" />
    <ServerIcon label="Settings" variant="settings" href="#settings" />
  </div>
</KitSection>

<KitSection title="QuickTile">
  <div class="tiles">
    <QuickTile icon="folder-plus" title="New project" description="Start from an empty folder" href="#new" />
    <QuickTile icon="folder" title="Open existing" description="A folder already in /work" href="#open" />
    <QuickTile
      icon="git-pull-request"
      title="Clone repository"
      description="From GitHub, GitLab or any git URL"
      href="#clone"
    />
  </div>
</KitSection>

<KitSection title="Composer">
  <Composer placeholder="Ask anything…" onsend={(body) => (sent = [...sent, body])} />
  {#each sent as line, i (i)}<p class="sent">{line}</p>{/each}
</KitSection>

<KitSection title="RichText">
  <RichText
    text="Reproduced on the devbox: a wrong pairing code prints the token at `Log.w`. Patch is **small**, @Tony will take it after CLUB-30, a long line so the chip lands mid-paragraph and wraps."
    mentionables={[
      { kind: 'agent', id: 'Tony', label: 'Tony', icon: 'user' },
      { kind: 'work', id: 'CLUB-30', label: 'CLUB-30', icon: 'git-pull-request', href: '#' },
    ]}
  />
</KitSection>

<KitSection title="ChatMessage">
  <ChatMessage name="You" avatar={null} time="16:20">Compare bubblewrap and nsjail.</ChatMessage>
  <ChatMessage name="Codex" avatar="/brands/agents/codex.svg" time="16:21">
    Both use namespaces. bubblewrap is smaller and has no config file.
  </ChatMessage>
</KitSection>

<style>
  .row {
    display: flex;
    gap: var(--space-6);
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: var(--space-5);
  }

  .sent {
    color: var(--grey);
  }
</style>
