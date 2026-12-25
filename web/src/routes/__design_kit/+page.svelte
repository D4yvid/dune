<script lang="ts">
import Logo from '#lib/components/Logo.svelte';
import ActionsDemo from '#lib/kit/demos/ActionsDemo.svelte';
import CardDemo from '#lib/kit/demos/CardDemo.svelte';
import FormDemo from '#lib/kit/demos/FormDemo.svelte';
import AvatarDemo from '#lib/kit/demos/AvatarDemo.svelte';
import MentionDemo from '#lib/kit/demos/MentionDemo.svelte';
import LoginDemo from '#lib/kit/demos/LoginDemo.svelte';
import NavDemo from '#lib/kit/demos/NavDemo.svelte';
import OnboardingDemo from '#lib/kit/demos/OnboardingDemo.svelte';
import ProjectDemo from '#lib/kit/demos/ProjectDemo.svelte';
import SettingsDemo from '#lib/kit/demos/SettingsDemo.svelte';
import ShellDemo from '#lib/kit/demos/ShellDemo.svelte';
import StatusDemo from '#lib/kit/demos/StatusDemo.svelte';
import TextSizeDemo from '#lib/kit/demos/TextSizeDemo.svelte';
import IconGallery from '#lib/kit/IconGallery.svelte';
import KitSection from '#lib/kit/KitSection.svelte';
import TypeSpecimen from '#lib/kit/TypeSpecimen.svelte';
</script>

<div class="kit">
  <header class="head">
    <Logo size={24} />
    <h1 class="title">dune <span class="dim">· kit</span></h1>
    <span class="hint">v9 components · review surface</span>
  </header>

  <main class="body">
    <KitSection title="Logo">
      <div class="row">
        {#each [24, 48, 72, 96] as const as size (size)}
          <Logo {size} />
        {/each}
        {#each [24, 48, 72, 96] as const as size (size)}
          <span class="mono"><Logo variant="mono" {size} /></span>
        {/each}
      </div>
    </KitSection>

    <KitSection title="Type">
      <TypeSpecimen />
    </KitSection>

    <KitSection title="Icon">
      <IconGallery />
    </KitSection>

    <ActionsDemo />
    <CardDemo />
    <AvatarDemo />
    <MentionDemo />
    <NavDemo />
    <StatusDemo />
    <TextSizeDemo />
    <LoginDemo />
    <OnboardingDemo />
    <ShellDemo />
  <FormDemo />
    <ProjectDemo />
    <SettingsDemo />
  </main>
</div>

<style>
  .kit {
    height: 100%;
    overflow-y: auto;
    background: var(--bg-dim);
  }

  .head {
    position: sticky;
    z-index: 1;
    top: 0;
    display: flex;
    align-items: center;
    gap: var(--space-5);
    height: var(--head-h);
    padding: 0 var(--space-7);
    padding-top: var(--pwa-safe-top, 0px);
    background: var(--bg-dim);
    border-bottom: 1px solid var(--bg3);
  }

  .title {
    font-size: var(--text);
    font-weight: 400;
    color: var(--fg-bright);
  }

  .dim,
  .hint {
    color: var(--grey);
  }

  .hint {
    margin-left: auto;
    font-size: var(--text-tiny);
  }

  .body {
    max-width: 1100px;
    padding: var(--space-6) var(--space-7) calc(var(--space-7) + var(--pwa-safe-bottom, 0px));
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: var(--space-7);
  }

  .mono {
    color: var(--fg-bright);
  }
</style>
