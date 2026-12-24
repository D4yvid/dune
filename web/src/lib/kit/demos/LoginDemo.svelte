<script lang="ts">
import { fixturesAuth } from '../../adapters/auth.ts';
import LoginForm from '../../components/LoginForm.svelte';
import TextInput from '../../components/TextInput.svelte';
import KitSection from '../KitSection.svelte';

async function tryFixture(password: string) {
  const result = await fixturesAuth.login(password);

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
  <p class="hint">Fixture password: <code>dune</code></p>
  <div class="stage"><LoginForm onsubmit={tryFixture} /></div>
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
