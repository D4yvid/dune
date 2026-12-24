<script lang="ts">
import type { LoginFailure } from '../adapters/auth.ts';
import Button from './Button.svelte';
import Logo from './Logo.svelte';
import TextInput from './TextInput.svelte';

let {
  onsubmit,
}: {
  /** Tries the password; resolves to why it failed, or null when it worked. */
  onsubmit: (password: string) => Promise<LoginFailure | null>;
} = $props();

const MESSAGES: Record<LoginFailure, string> = {
  unauthorized: 'Wrong password.',
  rate_limited: 'Too many attempts. Wait a minute and try again.',
  offline: 'Cannot reach dune. Check that the server is running.',
  bad_request: 'Something went wrong on the server. Try again.',
  unknown_command: 'Something went wrong on the server. Try again.',
  not_available: 'Something went wrong on the server. Try again.',
  unsupported_protocol: 'This app is out of date. Reload the page.',
  internal: 'Something went wrong on the server. Try again.',
};

const id = $props.id();
let password = $state('');
let failure = $state<LoginFailure | null>(null);
let pending = $state(false);

async function submit(event: SubmitEvent) {
  event.preventDefault();

  if (pending || password === '') return;

  pending = true;
  failure = await onsubmit(password);
  pending = false;
}

function focus(node: HTMLElement) {
  node.focus();
}
</script>

<div class="login">
  <div class="brand">
    <Logo size={48} />
    <h1 class="name">Dune</h1>
  </div>
  <form class="card" onsubmit={submit} novalidate>
    <TextInput
      label="Password"
      hideLabel
      type="password"
      placeholder="Enter your password"
      autocomplete="current-password"
      bind:value={password}
      invalid={failure !== null}
      describedby={failure ? `${id}-error` : undefined}
      {@attach focus}
    />
    <details class="forgot">
      <summary>Forgot password</summary>
      <div class="help">
        <p>
          The password lives on the server. In <code>compose.yaml</code>, set
          <code>DUNE_SERVER_PASSWORD</code> (or <code>DUNE_SERVER_PASSWORD_FILE</code> for a Docker
          secret), then run <code>docker compose up -d</code>.
        </p>
        <p>Or set it from a terminal on the server:</p>
        <pre><code>docker compose exec -u dune dune dune owner set-password --stdin</code></pre>
      </div>
    </details>
    {#if failure}
      <p class="error" id="{id}-error" role="alert">{MESSAGES[failure]}</p>
    {/if}
    <Button variant="primary" type="submit" disabled={pending}>Sign in</Button>
  </form>
</div>

<style>
  .login {
    display: grid;
    gap: var(--space-7);
    width: min(100%, 360px);
  }

  .brand {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-5);
  }

  .name {
    font-style: italic;
    color: var(--fg-bright);
  }

  .card {
    display: grid;
    gap: var(--space-4);
    padding: var(--space-7);
    border: 1px solid var(--bg3);
    background: var(--bg-dim);
  }

  .forgot {
    margin-top: calc(-1 * var(--space-2));
    font-size: var(--text-small);
    color: var(--grey);
  }

  .forgot summary {
    width: max-content;
    margin-left: auto;
    list-style: none;
    cursor: pointer;
  }

  .forgot summary::-webkit-details-marker {
    display: none;
  }

  .forgot summary:hover {
    color: var(--fg);
  }

  .help {
    display: grid;
    gap: var(--space-3);
    margin-top: var(--space-3);
    padding: var(--space-4);
    border-left: var(--accent-w) solid var(--purple);
    background: var(--bg0);
  }

  .help code {
    color: var(--aqua);
    font-family: inherit;
  }

  .help pre {
    margin: 0;
    overflow-x: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .error {
    color: var(--red);
  }

  .card :global(.btn) {
    justify-content: center;
  }
</style>
