<script lang="ts">
import { clubAgents, clubMessages } from '../../adapters/workspace-seed.ts';
import { seedMachines } from '../../adapters/workspace-seed-more.ts';
import AgentPopover from '../../components/AgentPopover.svelte';
import AgentProfile from '../../components/AgentProfile.svelte';
import ApprovalCard from '../../components/ApprovalCard.svelte';
import Avatar from '../../components/Avatar.svelte';
import InboxCard from '../../components/InboxCard.svelte';
import LimitRow from '../../components/LimitRow.svelte';
import MachineRow from '../../components/MachineRow.svelte';
import MemberRow from '../../components/MemberRow.svelte';
import Composer from '../../components/Composer.svelte';
import MessageParts from '../../components/MessageParts.svelte';
import PaneHeader from '../../components/PaneHeader.svelte';
import SeenLine from '../../components/SeenLine.svelte';
import TeamGroup from '../../components/TeamGroup.svelte';
import KitSection from '../KitSection.svelte';

let approval = $state<'pending' | 'approved'>('pending');
let sent = $state(0);
const tony = clubAgents.find((a) => a.name === 'Tony') ?? clubAgents[0];
const devs = clubAgents.filter((a) => a.team_id === 'club-devs');
const busy = seedMachines.filter((m) => m.used_by.length > 0);
</script>

<KitSection title="MessageParts">
  <MessageParts parts={clubMessages[0]?.parts ?? []} agents={clubAgents} />
  <MessageParts parts={clubMessages[3]?.parts ?? []} agents={clubAgents} />
  <SeenLine names={clubMessages[0]?.seen_by ?? []} />
</KitSection>

<KitSection title="ApprovalCard">
  <ApprovalCard
    title="plan v2: WA login flow"
    summary={'4 devs · 4 pentesters · est. 2 days\nCEO ok · CTO ok (Keystore) · Saul ok · improver: 2 notes'}
    state={approval}
    onapprove={() => (approval = 'approved')}
    onopen={() => {}}
    oncomment={() => {}}
  />
</KitSection>

<KitSection title="InboxCard">
  <div class="stack">
    <InboxCard
      kind="plan"
      title="Plan v2 ready"
      summary="Pearl wants to start the WA login flow: 4 devs, Keystore for tokens, ~2 days."
      href="#plan"
      where="#agents › WA login flow · club-device"
    />
    <InboxCard
      kind="deploy"
      title="Deploy to prod"
      summary="Pearl wants to reload nginx on prod with the new rate-limit config."
      href="#deploy"
      where="#agents › nginx rate limit · infra"
    />
    <InboxCard
      kind="merge"
      title="Merge ready"
      summary="fuzz adb bridge: tests green, pentest 0 findings, improver 1 note."
      href="#merge"
      where="#agents › fuzz adb bridge · dune"
    />
  </div>
</KitSection>

<KitSection title="Team and machines">
  <div class="column">
    <TeamGroup name="Devs" icon="code" tone="blue" count={devs.length}>
      {#each devs as agent (agent.name)}<MemberRow {agent} tone="blue" />{/each}
    </TeamGroup>
    {#each busy as machine (machine.id)}
      <MachineRow {machine} users={clubAgents.filter((a) => machine.used_by.includes(a.name))} />
    {/each}
  </div>
</KitSection>

<KitSection title="LimitRow">
  <div class="column">
    <LimitRow
      name="Claude Code"
      logo="/brands/agents/claude-code.svg"
      session={{ pct: 42, resets: 'in 2h' }}
      week={{ pct: 18, resets: 'in 3d' }}
    />
  </div>
</KitSection>

<KitSection title="AgentProfile">
  {#if tony}
    <div style:width="320px">
      <AgentProfile
        agent={tony}
        sessionHref="#"
        tail={[
          { kind: 'note', icon: 'zap', text: 'cancel may reset to IDLE' },
          { kind: 'tool', name: 'read', summary: 'LinkState.kt', status: 'running' },
        ]}
      />
    </div>
  {/if}
</KitSection>

<KitSection title="AgentPopover">
  {#if tony}
    <AgentPopover agent={tony} sessionHref="#" tail={[{ kind: 'tool', name: 'read', summary: 'LinkState.kt', status: 'running' }]}>
      <Avatar name={tony.name} src={tony.picture} size={32} status={tony.status} />
    </AgentPopover>
  {/if}
</KitSection>

<KitSection title="PaneHeader">
  <PaneHeader icon="hash" title="agents › WA login flow" meta="thread · 9 members · live" />
</KitSection>

<KitSection title="Composer with @">
  <Composer
    mentionables={clubAgents.map((a) => ({ kind: 'agent', id: a.name, label: a.name, icon: 'user', picture: a.picture }))}
    placeholder="Message # agents · @mention to steer"
    onsend={() => sent++}
  />
  <p class="sent">sent: {sent}</p>
</KitSection>

<style>
  .sent {
    color: var(--grey);
    font-size: var(--text-small);
  }

  .stack {
    display: grid;
    gap: var(--space-4);
  }

  .column {
    max-width: var(--right-w);
    background: var(--bg-dim);
  }
</style>
