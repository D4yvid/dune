<script lang="ts">
import { hostFiles, machineJoin } from '../../adapters/index.ts';
import type { SshConnection } from '../../adapters/machine-join.ts';
import Button from '../../components/Button.svelte';
import FilePicker from '../../components/FilePicker.svelte';
import Icon from '../../components/Icon.svelte';
import MachineAdded from './MachineAdded.svelte';
import RadioGroup from '../../components/RadioGroup.svelte';
import SettingRow from '../../components/SettingRow.svelte';
import TextInput from '../../components/TextInput.svelte';

/** SSH only: where it is, who to log in as and how; dune's server tests it before it saves. */
let { onback }: { onback: () => void } = $props();

let c = $state<SshConnection>({
  name: '',
  host: '',
  port: 22,
  user: '',
  auth: 'key',
  privateKey: '',
  publicKey: '',
  password: '',
});
let picking = $state<'privateKey' | 'publicKey' | null>(null);
let result = $state<{ ok: boolean; text: string } | null>(null);
let added = $state(false);
const SSH = `${hostFiles.home()}/.ssh`;

const test = async () => {
  const error = await machineJoin.test(c);
  result = error
    ? { ok: false, text: error }
    : { ok: true, text: `Reached ${c.user || 'it'}@${c.host}:${c.port}.` };
};

const add = async () => {
  await test();

  if (!result?.ok) return;

  machineJoin.addSsh(c);
  added = true;
};
</script>

{#snippet keyRow(key: 'privateKey' | 'publicKey', label: string)}
  <SettingRow {label} description={key === 'privateKey' ? 'Stays on the devbox; only dune reads it.' : 'The one in the server\'s authorized_keys.'} stacked>
    {#if picking === key}
      <FilePicker label={label} list={hostFiles.list} start={SSH} pick="file" onpick={(path) => ((c[key] = path), (picking = null))} oncancel={() => (picking = null)} />
    {:else}
      <div class="line">
        <span class={['path', { dim: !c[key] }]}><Icon name="key" />{c[key] || 'No file chosen'}</span>
        <Button onclick={() => (picking = key)}>Choose…</Button>
      </div>
    {/if}
  </SettingRow>
{/snippet}

<p class="step">SSH only · {added ? 'done' : 'the connection'}</p>

{#if added}
  <MachineAdded name={c.name || c.host} />
{:else}
  <p class="note"><Icon name="lock" />Only dune's server opens SSH connections. Agents never connect over SSH themselves; they ask dune to run a command.</p>
  <SettingRow label="Name" description="How dune and its agents call it.">
    <div class="field"><TextInput label="Name" hideLabel placeholder="prod" bind:value={c.name} /></div>
  </SettingRow>
  <SettingRow label="Host" description="Its address or hostname.">
    <div class="field"><TextInput label="Host" hideLabel placeholder="203.0.113.10" bind:value={c.host} /></div>
  </SettingRow>
  <SettingRow label="Port">
    <div class="field"><TextInput label="Port" hideLabel type="number" inputmode="numeric" value={String(c.port)} oninput={(e) => (c.port = Number(e.currentTarget.value) || 22)} /></div>
  </SettingRow>
  <SettingRow label="User" description="Who dune logs in as.">
    <div class="field"><TextInput label="User" hideLabel placeholder="deploy" bind:value={c.user} /></div>
  </SettingRow>
  <SettingRow label="Authentication" stacked>
    <RadioGroup
      legend="Authentication"
      choices={[
        { value: 'key', label: 'Key pair' },
        { value: 'password', label: 'Password' },
      ]}
      value={c.auth}
      onchange={(v) => (c.auth = v === 'password' ? 'password' : 'key')}
    />
  </SettingRow>
  {#if c.auth === 'key'}
    {@render keyRow('privateKey', 'Private key')}
    {@render keyRow('publicKey', 'Public key')}
  {:else}
    <SettingRow label="Password" description="Kept as a secret on the devbox.">
      <div class="field"><TextInput label="Password" hideLabel type="password" autocomplete="off" bind:value={c.password} /></div>
    </SettingRow>
  {/if}
  {#if result}<p class={['result', { ok: result.ok }]} role="status"><Icon name={result.ok ? 'check' : 'close'} />{result.text}</p>{/if}
  <div class="foot">
    <Button onclick={onback}><Icon name="chevron-left" />Back</Button>
    <span class="grow"></span>
    <Button onclick={test}><Icon name="plug" />Test connection</Button>
    <Button variant="primary" onclick={add}><Icon name="plus" />Add machine</Button>
  </div>
{/if}

<style>
  .note {
    display: flex;
    align-items: flex-start;
    gap: var(--icon-gap);
    margin-bottom: var(--space-4);
    color: var(--yellow);
  }

  .field {
    width: 260px;
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
  }

  .path {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--icon-gap);
    min-width: 0;
    color: var(--fg-bright);
    overflow-wrap: anywhere;
  }

  .path.dim {
    color: var(--grey);
  }

  .result {
    display: flex;
    align-items: center;
    gap: var(--icon-gap);
    margin-top: var(--space-5);
    color: var(--red);
  }

  .result.ok {
    color: var(--green);
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin-top: var(--space-6);
  }

  .grow {
    flex: 1;
  }

</style>
