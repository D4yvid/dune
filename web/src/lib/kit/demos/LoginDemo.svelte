<script lang="ts">
import { localAuth } from '../../adapters/auth.ts';
import { localStore } from '../../adapters/local-store.ts';
import LoginForm from '../../components/LoginForm.svelte';
import TextInput from '../../components/TextInput.svelte';
import KitSection from '../KitSection.svelte';

/** In memory, so trying the form here never signs this browser in. */
const demo = localAuth(localStore(null), 'design kit');

async function tryDemo(password: string) {
  const result = await demo.login(password);

  return result.ok ? null : result.code;
}
</script>

<KitSection title="TextInput">
  <div class="inputs">
    <TextInput label="Project name" placeholder="club-device" />
    <TextInput label="Password" type="password" invalid value="wrong" />
  </div>
</KitSection>

<KitSection title="LoginForm">
  <p class="hint">Demo password: <code>dune-demo</code></p>
  <div class="stage"><LoginForm onsubmit={tryDemo} /></div>
</KitSection>

<style>
  .inputs {
    display: grid;
    gap: var(--space-5);
    max-width: 320px;
  }

  .hint {
    margin-bottom: var(--space-4);
    color: var(--grey-dim);
  }

  .stage {
    display: grid;
    place-items: center;
    padding: var(--space-7);
    background: var(--bg-rail);
  }
</style>
